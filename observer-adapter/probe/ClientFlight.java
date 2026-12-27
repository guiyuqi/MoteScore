import java.io.BufferedWriter;
import java.io.OutputStreamWriter;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.regex.Pattern;
import jdk.jfr.consumer.*;

/**
 * Offline extraction for a dedicated Observer VM. Never print command lines,
 * dynamic thread names, paths, event payloads, object values or stack traces.
 */
final class ClientFlight {
    private static final Pattern UNSAFE = Pattern.compile("[^a-zA-Z0-9_.$<>\\[\\]; /()-]");

    private static String bounded(String name) {
        return UNSAFE.matcher(name.substring(0, Math.min(160, name.length()))).replaceAll("?");
    }

    private static String thread(RecordedEvent e) {
        RecordedThread t = e.hasField("sampledThread") ? e.getThread("sampledThread") : e.getThread();
        if (t == null) return "unknown";
        String name = t.getJavaName();
        if (name == null) name = t.getOSName();
        if (name == null) return "unknown";
        for (String group : GROUPS) if (name.startsWith(group)) return group;
        return "other";
    }

    private static final String[] GROUPS = {
        "Render thread", "Netty", "Worker", "ForkJoinPool", "IO-Worker", "Sound engine",
        "VM Thread", "GC Thread", "G1", "ZWorker", "JFR", "C1 Compiler", "C2 Compiler", "main"
    };

    private static String site(RecordedEvent e) {
        var trace = e.getStackTrace();
        if (trace == null) return "unknown";
        String top = null;
        for (var frame : trace.getFrames()) {
            if (!frame.isJavaFrame()) continue;
            var m = frame.getMethod();
            String owner = m.getType().getName();
            if (top == null) top = owner + "." + m.getName();
            if (owner.startsWith("java.") || owner.startsWith("jdk.") || owner.startsWith("sun.")) continue;
            return bounded(owner + "." + m.getName());
        }
        return top == null ? "unknown" : bounded(top);
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 1) throw new IllegalArgumentException("expected JFR path");
        long from = Long.MAX_VALUE, to = Long.MIN_VALUE, pid = -1, lost = 0, boot = -1;
        boolean named = false;
        try (var input = new RecordingFile(Path.of(args[0]));
             var out = new BufferedWriter(new OutputStreamWriter(System.out, StandardCharsets.UTF_8))) {
            while (input.hasMoreEvents()) {
                RecordedEvent e = input.readEvent();
                String name = e.getEventType().getName();
                long at = e.getEndTime().toEpochMilli();
                from = Math.min(from, e.getStartTime().toEpochMilli());
                to = Math.max(to, at);
                switch (name) {
                    case "jdk.JVMInformation" -> {
                        long id = e.getLong("pid");
                        if (pid != -1 && pid != id) throw new IllegalArgumentException("mixed JVMs");
                        pid = id;
                        boot = e.getLong("jvmStartTime");
                    }
                    case "jdk.ActiveRecording" -> named |= "mcfx_client".equals(e.getString("name"));
                    case "jdk.DataLoss" -> lost += e.getLong("amount");
                    case "jdk.GCPhasePause", "jdk.GCPhasePauseLevel1", "jdk.GCPhasePauseLevel2",
                         "jdk.GCPhasePauseLevel3", "jdk.GCPhasePauseLevel4" -> {
                        int level = name.equals("jdk.GCPhasePause") ? 0 : name.charAt(name.length()-1) - '0';
                        out.write("phase\t" + at + "\t" + e.getDuration().toNanos() + "\t" + e.getLong("gcId")
                                + "\t" + level + "\t" + bounded(e.getString("name")) + "\n");
                    }
                    case "jdk.MetaspaceSummary", "jdk.GCHeapSummary" -> {
                        if (!"After GC".equals(e.getString("when"))) continue;
                        if (name.equals("jdk.MetaspaceSummary")) {
                            RecordedObject pool = e.getValue("metaspace");
                            out.write("metaspace\t" + at + "\t" + pool.getLong("used") + "\n");
                        } else {
                            out.write("heap\t" + at + "\t" + e.getLong("heapUsed") + "\n");
                        }
                    }
                    case "jdk.ClassLoadingStatistics" ->
                        out.write("unloaded\t" + at + "\t" + e.getLong("unloadedClassCount") + "\n");
                    case "jdk.ClassUnload" -> out.write("unload\t" + at + "\n");
                    case "jdk.ObjectAllocationSample" ->
                        out.write("allocation\t" + at + "\t" + e.getLong("weight") + "\t" + thread(e) + "\t"
                                + bounded(e.getClass("objectClass").getName()) + "\t" + site(e) + "\n");
                    case "jdk.ExecutionSample", "jdk.NativeMethodSample" ->
                        out.write("sample\t" + at + "\t" + thread(e) + "\t" + site(e) + "\n");
                    case "jdk.ThreadPark", "jdk.JavaMonitorEnter", "jdk.JavaMonitorWait", "jdk.ThreadSleep",
                         "jdk.SocketRead", "jdk.SocketWrite", "jdk.FileRead", "jdk.FileWrite", "jdk.ZAllocationStall" -> {
                        String who = thread(e);
                        if ("Render thread".equals(who) || "Netty".equals(who) || name.equals("jdk.ZAllocationStall")) {
                            out.write("wait\t" + at + "\t" + e.getDuration().toNanos() + "\t" + who
                                    + "\t" + name + "\t" + site(e) + "\n");
                        }
                    }
                    default -> {}
                }
            }
            if (from > to) throw new IllegalArgumentException("empty recording");
            out.write("meta\t" + from + "\t" + to + "\t" + pid + "\t" + boot + "\t" + lost + "\t" + named + "\n");
        }
    }
}
