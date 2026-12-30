package mcfx.lab;

import java.io.*;
import java.nio.ByteBuffer;
import java.nio.channels.FileChannel;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.lang.management.ManagementFactory;
import com.sun.management.ThreadMXBean;
import java.lang.reflect.Proxy;
import java.util.concurrent.*;
import java.util.concurrent.atomic.*;

/** Only emit lab markers. No I/O, sleeps or future waits on either game thread. */
public final class Trace {
    private static final LinkedBlockingQueue<String> records = new LinkedBlockingQueue<>(8192);
    private static final AtomicLong dropped = new AtomicLong();
    private static final AtomicBoolean probing = new AtomicBoolean();
    private static volatile Executor eventLoop;
    private static volatile long lastMarker;
    private static void emit(String row) {
        if (!records.offer(row)) dropped.incrementAndGet();
    }
    private static final ThreadMXBean mx = ManagementFactory.getPlatformMXBean(ThreadMXBean.class);
    private static final boolean detailed = !Boolean.getBoolean("mcfx.basic") && mx != null;
    private static final boolean phases = detailed && Boolean.getBoolean("mcfx.phases");
    private static final long[] splits = new long[14];
    private static int stages;
    public static void stage(int id) {
        if (!phases) return;
        if (++stages != id) { stages=100; return; }
        splits[2*id-2] = System.nanoTime()-start;
        splits[2*id-1] = cpu ? ticks(mx.getCurrentThreadCpuTime(),cpu0) : -1;
    }
    private static boolean contention, cpu, allocation;
    public static void begin() {
        try {
            var log = new BufferedWriter(new FileWriter("mcfx-clock.tsv"));
            log.write("clock 2\n");
            if (detailed) {
                cpu = mx.isCurrentThreadCpuTimeSupported() && mx.isThreadCpuTimeEnabled();
                allocation = mx.isThreadAllocatedMemorySupported() && mx.isThreadAllocatedMemoryEnabled();
                if (mx.isThreadContentionMonitoringSupported()) {
                    mx.setThreadContentionMonitoringEnabled(true);
                    contention = mx.isThreadContentionMonitoringEnabled();
                }
                log.write("proc "+ProcessHandle.current().pid()+" main1\n");
                if (phases) log.write("stages 1\n");
            }
            log.flush();
            Thread.ofPlatform().daemon().name("MCFX-clock").start(() -> {
                var runtime = ManagementFactory.getRuntimeMXBean();
                long previous=System.nanoTime(), anchor=0;
                boolean triedSchedule=false;
                FileChannel schedule=null;
                var counters=ByteBuffer.allocate(128);
                try (log) {
                    while (true) {
                        String line;
                        while ((line=records.poll())!=null) {
                            log.write(line);
                            log.newLine();
                        }
                        long now=System.nanoTime();
                        if (now-anchor>=250_000_000L || anchor==0) {
                            long uptime=runtime.getUptime();
                            long wall=System.currentTimeMillis();
                            anchor=System.nanoTime();
                            if (detailed) log.write("wall "+now+" "+wall+" "+anchor+"\n");
                            log.write("anchor "+now+" "+uptime+" "+anchor+" "+dropped.get()+"\n");
                        }
                        Executor loop=eventLoop;
                        if (loop!=null && now-lastMarker<2_000_000_000L) {
                            log.write("beat "+previous+" "+now+"\n");
                            if (detailed && !triedSchedule) {
                                triedSchedule=true;
                                schedule=openScheduler();
                            }
                            if (schedule!=null) {
                                try {
                                    counters.clear();
                                    int bytes=schedule.read(counters,0);
                                    long when=System.nanoTime();
                                    if (bytes>0) log.write("sched "+when+" "+new String(
                                        counters.array(),0,bytes,StandardCharsets.US_ASCII).trim()+"\n");
                                } catch (IOException ignored) {
                                    try { schedule.close(); } catch (IOException closed) {}
                                    schedule=null;
                                }
                            }
                            if (probing.compareAndSet(false,true)) {
                                try {
                                    loop.execute(() -> {
                                        emit("loop "+now+" "+System.nanoTime());
                                        probing.set(false);
                                    });
                                } catch (RejectedExecutionException closed) { probing.set(false); }
                            }
                        }
                        previous=now;
                        log.flush();
                        Thread.sleep(20);
                    }
                } catch (IOException e) { throw new UncheckedIOException(e); }
                  catch (InterruptedException e) { Thread.currentThread().interrupt(); }
            });
        } catch (IOException e) { throw new UncheckedIOException(e); }
    }
    // Linux-only, sampled by the recorder. No procfs access on a game thread.
    private static FileChannel openScheduler() {
        try (var tasks=Files.newDirectoryStream(Path.of("/proc/self/task"))) {
            Path match=null;
            for (var task:tasks) {
                try {
                    if ("Server thread".equals(Files.readString(task.resolve("comm")).trim())) {
                        if (match!=null) return null;
                        match=task.resolve("schedstat");
                    }
                } catch (IOException exited) {}
            }
            if (match!=null) return FileChannel.open(match,StandardOpenOption.READ);
        } catch (IOException | SecurityException absent) {}
        return null;
    }
    private static final ConcurrentHashMap<Object,String> pending = new ConcurrentHashMap<>();
    private static long start, functions, particleStart, particleNs;
    private static int commands;
    private static long top, cpu0, bytes0, blocked0, waited0, dispatch, first, last;
    private static long ticks(long after, long before) {
        return before>=0 && after>=before ? after-before : -1;
    }
    // Only take two sets of thread counters per tick, never per command.
    // ThreadInfo has no stack here. Monitor times have millisecond resolution.
    private static void baseline() {
        cpu0 = cpu ? mx.getCurrentThreadCpuTime() : -1;
        bytes0 = allocation ? mx.getCurrentThreadAllocatedBytes() : -1;
        var info = contention ? mx.getThreadInfo(Thread.currentThread().threadId(),0) : null;
        blocked0 = info==null ? -1 : info.getBlockedTime();
        waited0 = info==null ? -1 : info.getWaitedTime();
    }
    private static void report() {
        long cpuNs = cpu ? ticks(mx.getCurrentThreadCpuTime(),cpu0) : -1;
        long allocated = allocation ? ticks(mx.getCurrentThreadAllocatedBytes(),bytes0) : -1;
        var info = contention ? mx.getThreadInfo(Thread.currentThread().threadId(),0) : null;
        long blocked = info==null ? -1 : ticks(info.getBlockedTime(),blocked0);
        long waited = info==null ? -1 : ticks(info.getWaitedTime(),waited0);
        emit(marked+" main "+cpuNs+" "+allocated+" "+blocked+" "+waited+" "+dispatch+" "+first+" "+last);
        if (phases) {
            var row = new StringBuilder(marked).append(" stages ").append(stages);
            for (long split:splits) row.append(" ").append(split);
            emit(row.toString());
        }
    }
    private static String marked;
    private static long saveStart, saveNs;
    public static void save() { saveStart = System.nanoTime(); }
    public static void saveEnd() { saveNs += System.nanoTime() - saveStart; }
    public static void tick(int untilSave) {
        stages=0;
        start = System.nanoTime();
        if (detailed) baseline();
        top = first = last = 0;
        saveNs = 0;
        if (untilSave%10 == 0) emit("next "+start+" "+untilSave);
        functions = particleNs = 0;
        commands = 0;
        marked = null;
    }
    // Only a disposable control run needs an independent tick clock. A/B/C
    // share this cost, including ticks with no outgoing player marker at all.
    private static final boolean control = Boolean.getBoolean("mcfx.markerControl");
    public static void tickEnd() {
        if (control) emit("control "+start+" "+System.nanoTime()+" "+commands+" "+saveNs);
        if (marked != null) {
            long end = System.nanoTime();
            if (detailed) report();
            emit(marked+" end "+end+" "+saveNs);
        }
    }
    public static void functions() { functions = System.nanoTime(); }
    public static void entry() { top = System.nanoTime(); }
    public static void particle() {
        particleStart = System.nanoTime();
        if (commands == 0) first = particleStart;
    }
    public static void particleEnd() { last = System.nanoTime(); particleNs += last-particleStart; commands++; }
    public static void enqueue(Object packet) {
        if (!packet.getClass().getName().equals("afn")) return;
        long now=System.nanoTime();
        try {
            var getter = packet.getClass().getMethod("b");
            String text=(String)getter.getReturnType().getMethod("getString").invoke(getter.invoke(packet));
            if (!text.matches("MCFX[|][0-9a-f]{16}[|][0-9]{1,4}") || pending.size()>=4096) return;
            dispatch = top;
            marked = text.substring(5);
            pending.put(packet,marked+" write "+start+" "+functions+" "+particleNs+" "+commands+" "+now);
        } catch (ReflectiveOperationException ignored) { /* missing timing is reported by the reader */ }
    }
    // Trace is loaded by the bootstrap loader. Resolve bundled Netty through
    // the channel's own loader without mutating the Minecraft class path.
    private static Class<?> netty(Object ref, String name) throws ClassNotFoundException {
        return Class.forName("io.netty."+name,false,ref.getClass().getClassLoader());
    }
    public static Object promise(Object promise,Object packet) {
        if (!packet.getClass().getName().equals("afn") || !pending.containsKey(packet)) return promise;
        try {
            return netty(promise,"channel.ChannelPromise").getMethod("unvoid").invoke(promise);
        } catch (ReflectiveOperationException | RuntimeException e) { return promise; }
    }
    public static void write(Object future,Object packet) {
        if (!packet.getClass().getName().equals("afn")) return;
        long now=System.nanoTime();
        String row=pending.remove(packet);
        if (row==null) return;
        emit(row+" "+now);
        String key=row.substring(0,row.indexOf(' '));
        try {
            var cf=netty(future,"channel.ChannelFuture");
            var channel=cf.getMethod("channel").invoke(future);
            eventLoop=(Executor)netty(channel,"channel.Channel").getMethod("eventLoop").invoke(channel);
            lastMarker=now;
            var listener=netty(future,"util.concurrent.GenericFutureListener");
            var success=cf.getMethod("isSuccess");
            Object callback=Proxy.newProxyInstance(listener.getClassLoader(),new Class<?>[]{listener},
                (proxy,method,args) -> {
                    if (method.getName().equals("operationComplete")) {
                        long end=System.nanoTime();
                        emit(key+" complete "+end+" "+(Boolean.TRUE.equals(success.invoke(args[0]))?1:0));
                    }
                    return null;
                });
            cf.getMethod("addListener",listener).invoke(future,callback);
        } catch (ReflectiveOperationException | RuntimeException e) {
            emit(key+" complete "+System.nanoTime()+" 0");
        }
    }
}
