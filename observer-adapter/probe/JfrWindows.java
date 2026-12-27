import java.nio.file.Path;
import java.time.Instant;
import jdk.jfr.consumer.*;

/**
 * Stream timing metadata from a local recording. No command lines, paths,
 * thread names, user payloads or stack objects are printed.
 */
final class JfrWindows {
    private static long ns(Instant at) {
        return at.getEpochSecond()*1_000_000_000L + at.getNano();
    }

    // Optional offline diagnostics for one explicitly requested server tick.
    // Emit bounded method names only, never locals, user strings or paths.
    private static void stacks(RecordedEvent e, long at, long first, long last) {
        if (at < first-1_000_000_000L || at >= last+1_000_000_000L) return;
        String event = e.getEventType().getName();
        if (!e.hasField("sampledThread") && !e.hasField("eventThread")) return;
        RecordedThread thread = e.hasField("sampledThread") ? e.getThread("sampledThread") : e.getThread();
        if (thread==null || !"Server thread".equals(thread.getJavaName())) return;
        RecordedStackTrace trace = e.getStackTrace();
        boolean sample = event.equals("jdk.ExecutionSample") || event.equals("jdk.NativeMethodSample");
        if (trace==null && !sample) return;
        var frames = new java.util.StringJoiner(" > ");
        int limit=12;
        if (trace!=null) for (var f:trace.getFrames()) {
            if (!f.isJavaFrame()) continue;
            var m=f.getMethod();
            String name=m.getType().getName()+"."+m.getName();
            frames.add(name.replaceAll("[^a-zA-Z0-9_.$<>]","?"));
            if (--limit==0) break;
        }
        System.out.println(at+"\t"+event+"\t"+frames);
    }

    public static void main(String[] args) throws Exception {
        boolean inspect=args.length==3;
        if (!inspect && args.length!=1) throw new IllegalArgumentException("expected JFR path [startNs endNs]");
        long first=inspect ? Long.parseLong(args[1]) : 0;
        long last=inspect ? Long.parseLong(args[2]) : 0;
        long from = Long.MAX_VALUE, to = Long.MIN_VALUE, pid = -1, lost = 0;
        try (var input = new RecordingFile(Path.of(args[0]))) {
            while (input.hasMoreEvents()) {
                RecordedEvent event=input.readEvent();
                String name=event.getEventType().getName();
                long start=ns(event.getStartTime()), end=ns(event.getEndTime());
                if (inspect) {
                    stacks(event,start,first,last);
                    continue;
                }
                from=Math.min(from,start);
                to=Math.max(to,end);
                String scope="jvm", method="-";
                switch (name) {
                    case "jdk.JVMInformation" -> { pid=event.getLong("pid"); continue; }
                    case "jdk.DataLoss" -> { lost+=event.getLong("amount"); continue; }
                    case "jdk.GCPhasePause", "jdk.Compilation" -> {}
                    case "jdk.FileRead", "jdk.FileWrite", "jdk.SocketRead", "jdk.SocketWrite",
                         "jdk.ThreadPark", "jdk.ThreadSleep", "jdk.JavaMonitorEnter",
                         "jdk.JavaMonitorWait", "jdk.ExecutionSample", "jdk.NativeMethodSample" -> {
                        RecordedThread thread = event.hasField("sampledThread")
                            ? event.getThread("sampledThread") : event.getThread();
                        if (thread==null || !"Server thread".equals(thread.getJavaName())) continue;
                        scope="server";
                        RecordedStackTrace trace=event.getStackTrace();
                        if (trace!=null) {
                            for (var frame:trace.getFrames()) {
                                if (!frame.isJavaFrame()) continue;
                                var m=frame.getMethod();
                                method=(m.getType().getName()+"."+m.getName()).replace('\t',' ').replace('\n',' ');
                                break;
                            }
                        }
                    }
                    default -> { continue; }
                }
                System.out.println(start+"\t"+end+"\t"+scope+"\t"+name+"\t"+method);
            }
        }
        if (inspect) return;
        if (from>to) throw new IllegalArgumentException("empty JFR");
        System.out.println(from+"\t"+to+"\tmeta\t"+pid+"\t"+lost);
    }
}
