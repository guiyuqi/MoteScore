import java.nio.file.Path;
import java.time.Instant;
import jdk.jfr.consumer.*;

/** Export bounded labels only. Stack traces and JVM arguments stay local. */
final class JfrMemory {
    private static long ns(Instant instant) {
        return instant.getEpochSecond()*1_000_000_000L + instant.getNano();
    }

    private static String origin(RecordedEvent e) {
        var stack=e.getStackTrace();
        if(stack==null) return "unknown";
        for(var f:stack.getFrames()) {
            if(!f.isJavaFrame()) continue;
            var name=f.getMethod().getType().getName();
            if(name.startsWith("com.mojang.brigadier.")) return "brigadier";
            if(name.startsWith("mcfx.lab.")) return "probe";
            if(name.startsWith("io.netty.")) return "netty";
        }
        return "other";
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 1) throw new IllegalArgumentException("expected one JFR path");
        try(var file=new RecordingFile(Path.of(args[0]))) {
            while(file.hasMoreEvents()) {
                var e=file.readEvent();
                var name=e.getEventType().getName();
                long start=ns(e.getStartTime()), end=ns(e.getEndTime());
                long id=-1, value=end-start;
                String label;
                switch(name) {
                    case "jdk.ObjectAllocationSample" -> {
                        label=origin(e);
                        value=e.getLong("weight");
                    }
                    case "jdk.GCPhaseParallel", "jdk.GCPhasePause", "jdk.GarbageCollection" -> {
                        label=e.getString("name");
                        id=e.getLong("gcId");
                    }
                    case "jdk.ClassLoadingStatistics" -> {
                        label="unloaded";
                        value=e.getLong("unloadedClassCount");
                    }
                    case "jdk.MetaspaceSummary", "jdk.GCHeapSummary" -> {
                        if (!"After GC".equals(e.getString("when"))) continue;
                        id=e.getLong("gcId");
                        if ("jdk.MetaspaceSummary".equals(name)) {
                            label="metaspace";
                            RecordedObject pool=e.getValue("metaspace");
                            value=pool.getLong("used");
                        } else {
                            label="heap";
                            value=e.getLong("heapUsed");
                        }
                    }
                    case "jdk.EvacuationInformation" -> {
                        label="copied";
                        id=e.getLong("gcId");
                        value=e.getLong("bytesCopied");
                    }
                    case "jdk.ZAllocationStall" -> label="stall";
                    default -> { continue; }
                }
                System.out.println(name+"\t"+start+"\t"+end+"\t"+id+"\t"+label+"\t"+value);
            }
        }
    }
}
