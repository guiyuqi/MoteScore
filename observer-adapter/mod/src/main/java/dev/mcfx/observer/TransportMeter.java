package dev.mcfx.observer;

import java.io.IOException;
import java.lang.management.ManagementFactory;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.*;
import java.util.concurrent.ScheduledFuture;
import java.util.concurrent.TimeUnit;
import dev.mcfx.observer.mixin.ConnectionAccess;
import io.netty.channel.EventLoop;
import io.netty.util.concurrent.SingleThreadEventExecutor;

/**
 * Sample the dedicated client's own event loop only. No socket reads or
 * protocol changes. A slow wakeup schedules the next pulse from now, never a
 * burst of overdue samples. Keep a bounded primitive log until the last frame.
 */
final class TransportMeter {
    private static final int PERIOD_MS = 25, LIMIT = 8192;
    private final java.lang.management.ThreadMXBean cpu = ManagementFactory.getThreadMXBean();
    private final boolean timed = cpu.isCurrentThreadCpuTimeSupported() && cpu.isThreadCpuTimeEnabled();
    private final long[] time = new long[LIMIT], used = new long[LIMIT];
    private final int[] tasks = new int[LIMIT];
    private long start, last, thread;
    private int size, dropped;
    private boolean changed;
    private ScheduledFuture<?> future;

    void start(long origin) {
        var handler = Objects.requireNonNull(Observer.mc().getNetworkHandler());
        var connection = (ConnectionAccess)(Object)handler.getConnection();
        EventLoop loop = connection.mcfxChannel().eventLoop();
        start = origin;
        future = loop.scheduleWithFixedDelay(() -> sample(loop), 0, PERIOD_MS, TimeUnit.MILLISECONDS);
    }

    private synchronized void sample(EventLoop loop) {
        if (last != 0) return;
        if (size == LIMIT) { dropped++; return; }
        long id = Thread.currentThread().threadId();
        if (size == 0) thread = id;
        if (thread != id) changed = true;
        time[size] = System.nanoTime() - start;
        used[size] = timed ? cpu.getCurrentThreadCpuTime() : -1;
        tasks[size] = loop instanceof SingleThreadEventExecutor executor ? executor.pendingTasks() : -1;
        size++;
    }

    synchronized void stop() {
        if (future != null) future.cancel(false);
        last = System.nanoTime();
    }

    // The sibling power file is produced by the existing Windows heartbeat
    // process and contains only epoch and whether AC power was present.
    private static List<long[]> power(long epoch, long endMs) {
        List<long[]> out = new ArrayList<>();
        for (String name : List.of("observer-power.tsv.1","observer-power.tsv")) {
            Path file = Path.of(name);
            try {
                if (!Files.isRegularFile(file) || Files.size(file) > 100000) continue;
                for (String line : Files.readAllLines(file)) {
                    String[] parts = line.split(" ");
                    if (parts.length != 2) continue;
                    long t = Long.parseLong(parts[0]) - epoch;
                    if (t >= -1200 && t <= endMs) out.add(new long[]{t, Long.parseLong(parts[1])});
                }
            } catch (NumberFormatException | IOException ignored) {}
        }
        return out;
    }

    synchronized Map<String,Object> report(long epoch) {
        long endMs = (last - start) / 1_000_000L;
        List<long[]> rows = new ArrayList<>(size);
        for (int i=0;i<size;i++)
            rows.add(new long[]{time[i]/1000,used[i] < 0 ? -1 : (used[i] - used[0])/1000,tasks[i]});
        return Map.of("version",1,"periodMs",PERIOD_MS,"pulses",rows,"endMs",endMs,
            "changed",changed,"dropped",dropped,"power",power(epoch,endMs));
    }
}
