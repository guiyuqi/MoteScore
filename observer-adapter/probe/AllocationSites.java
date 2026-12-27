import java.nio.file.Path;
import java.time.Instant;
import java.util.StringJoiner;
import java.util.regex.Pattern;
import jdk.jfr.consumer.*;

/** Offline 1.21.8 lab reader. Export no command lines, thread names, locals or paths. */
final class AllocationSites {
    private static final Pattern HIDDEN = Pattern.compile("[./+]0x[0-9a-fA-F]+");
    private static final Pattern UNSAFE = Pattern.compile("[^a-zA-Z0-9_.$<>\\[\\]]");

    private static long ns(Instant t) {
        return t.getEpochSecond() * 1_000_000_000L + t.getNano();
    }

    private static String label(String s) {
        s = HIDDEN.matcher(s).replaceAll("");
        return UNSAFE.matcher(s.substring(0, Math.min(s.length(), 144))).replaceAll("?");
    }

    private static String thread(RecordedThread t) {
        String name = t == null ? null : t.getJavaName();
        if (name == null) return "unknown";
        if (name.equals("Server thread")) return "main";
        if (name.startsWith("Netty")) return "netty";
        if (name.startsWith("MCFX") || name.startsWith("mcfx")) return "probe";
        return "other";
    }

    // Preserve the event thread, including native Z workers, without exporting
    // arbitrary thread names (e.g. RCON names can contain an address).
    private static void page(RecordedEvent e, long start, long end) {
        var t = e.getThread();
        String group = thread(t);
        if (t != null && t.getJavaName() == null && t.getOSName() != null) {
            if (t.getOSName().startsWith("ZWorkerYoung")) group = "gc-young";
            else if (t.getOSName().startsWith("ZWorkerOld")) group = "gc-old";
            else if (t.getOSName().startsWith("ZWorker")) group = "gc";
            else group = "native";
        }
        var frames = new StringJoiner("|");
        if (e.getStackTrace() != null) {
            int depth = 0;
            for (var f : e.getStackTrace().getFrames()) {
                if (!f.isJavaFrame()) continue;
                var m = f.getMethod();
                frames.add(label(m.getType().getName() + "." + m.getName()));
                if (++depth == 5) break;
            }
        }
        System.out.println("page\t" + start + "\t" + end + "\t" + group + "\t"
                + (t == null ? -1 : t.getOSThreadId()) + "\t" + label(e.getString("type"))
                + "\t" + e.getLong("size") + "\t" + e.getLong("committed")
                + "\t" + e.getBoolean("nonBlocking") + "\t" + frames);
    }

    // Names from the same local Yarn 1.21.8 mappings as LabAgent. Pick one
    // category per trace. A nested Netty write can still have apf on its stack.
    private static String context(String owner) {
        if (owner.startsWith("mcfx.lab.")) return "probe";
        if (owner.startsWith("io.netty.")) return "network";
        if (owner.startsWith("com.mojang.brigadier.")) return "brigadier";
        return switch (owner) {
            case "apf", "aee" -> "particle";
            case "hd" -> "selector";
            case "wd", "wg", "zm", "avf" -> "network";
            case "ho", "el", "amt", "aon", "ib" -> "function";
            case "aty", "atf", "egi", "dnr", "aub" -> "world";
            default -> "";
        };
    }

    private static void sample(RecordedEvent e, long start) {
        var cls = e.getClass("objectClass");
        var trace = e.getStackTrace();
        var frames = new StringJoiner("|");
        int depth = 0;
        String category = "", origin = "";
        if (trace != null) for (var f : trace.getFrames()) {
            if (!f.isJavaFrame()) continue;
            var m = f.getMethod();
            String owner = m.getType().getName();
            if (depth++ < 8) frames.add(label(owner + "." + m.getName()));
            String match = context(owner);
            if (!match.isEmpty() && (category.isEmpty() || match.equals("probe"))) {
                category = match;
                origin = label(owner + "." + m.getName());
            }
        }
        String type = cls == null ? "unknown" : label(cls.getName());
        if (category.isEmpty()) category = depth == 0 ? "unknown" : "other";
        System.out.println("sample\t" + start + "\t" + e.getLong("weight") + "\t" + thread(e.getThread())
                + "\t" + type + "\t" + category + "\t" + origin + "\t" + frames);
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 1) throw new IllegalArgumentException("expected JFR path");
        long from = Long.MAX_VALUE, to = Long.MIN_VALUE, pid = -1, loss = 0;
        try (var file = new RecordingFile(Path.of(args[0]))) {
            while (file.hasMoreEvents()) {
                var e = file.readEvent();
                long start = ns(e.getStartTime()), end = ns(e.getEndTime());
                from = Math.min(from, start);
                to = Math.max(to, end);
                switch (e.getEventType().getName()) {
                    case "jdk.JVMInformation" -> {
                        long value = e.getLong("pid");
                        if (pid > 0 && pid != value) throw new IllegalStateException("mixed JVMs");
                        pid = value;
                    }
                    case "jdk.DataLoss" -> loss += e.getLong("amount");
                    case "jdk.GCPhasePause", "jdk.ZAllocationStall" ->
                        System.out.println(e.getEventType().getName() + "\t" + start + "\t" + end);
                    case "jdk.ObjectAllocationSample" -> sample(e, start);
                    case "jdk.ZPageAllocation" -> page(e, start, end);
                    case "jdk.GCPhaseConcurrent" -> {
                        if ("Concurrent Relocate".equals(e.getString("name")))
                            System.out.println("relocate\t" + start + "\t" + end + "\t" + e.getInt("gcId"));
                    }
                }
            }
        }
        System.out.println("meta\t" + from + "\t" + to + "\t" + pid + "\t" + loss);
    }
}
