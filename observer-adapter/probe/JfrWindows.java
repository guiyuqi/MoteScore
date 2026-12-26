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

    public static void main(String[] args) throws Exception {
        if (args.length != 1) throw new IllegalArgumentException("expected one JFR path");
        long from = Long.MAX_VALUE, to = Long.MIN_VALUE, pid = -1, lost = 0;
        try (var input = new RecordingFile(Path.of(args[0]))) {
            while (input.hasMoreEvents()) {
                RecordedEvent event=input.readEvent();
                String name=event.getEventType().getName();
                long start=ns(event.getStartTime()), end=ns(event.getEndTime());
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
        if (from>to) throw new IllegalArgumentException("empty JFR");
        System.out.println(from+"\t"+to+"\tmeta\t"+pid+"\t"+lost);
    }
}
