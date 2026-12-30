package dev.mcfx.observer;

import java.lang.management.ManagementFactory;
import java.nio.file.*;
import java.io.IOException;
import java.util.*;
import java.util.concurrent.atomic.AtomicLong;

/** A sample spans consecutive GameRenderer entries. Inclusive CPU/wall times
 * describe the main thread. Swap may include event polling or driver waits. */
final class FrameMeter {
    record Frame(int tick, double elapsedMs, double intervalMs, double renderMs, double swapMs,
                 double spawnMs, double updateMs, double cpuMs, double watchdogMs, int created, Pacing sync) {}
    // Pairs of offsets relative to this frame's start on the same clock as fences.
    // A missing pair is -1/-1. A duplicate is an invalid sample, never zero time.
    record Pacing(long[] ns, int limit, boolean focused, boolean duplicate) {}
    private long[] ns;
    private int limit;
    private boolean duplicate;

    void mark(int index, int cap) {
        if (ns == null) return;
        long now = System.nanoTime();
        if ((index == 2 || index == 3) && ns[5] >= 0) index += 4;
        if (ns[index] >= 0) duplicate = true;
        ns[index] = now-last;
        if (cap > 0) limit = cap;
    }

    private Pacing sample() {
        if (!Observer.PACING) return null;
        Pacing row = new Pacing(ns, limit, Observer.mc().isWindowFocused(), duplicate);
        ns = new long[12];
        Arrays.fill(ns,-1L);
        duplicate = false;
        limit = 0;
        return row;
    }
    record Load(double elapsedMs, long heapBytes, long processCpuNs) {}
    private final java.lang.management.ThreadMXBean cpu = ManagementFactory.getThreadMXBean();
    private final boolean timed = cpu.isCurrentThreadCpuTimeSupported() && cpu.isThreadCpuTimeEnabled();
    private final java.lang.management.OperatingSystemMXBean os = ManagementFactory.getOperatingSystemMXBean();
    private final AtomicLong longest = new AtomicLong();
    private volatile long pulse;
    private volatile boolean active;
    private long last, lastCpu, render, swap, spawn, tick, swapStart, spawnStart, wall;
    private int created;
    long burst;
    int handled;
    final List<Frame> frames = new ArrayList<>();
    final List<Load> loads = new ArrayList<>();

    void start() {
        wall = System.currentTimeMillis();
        pulse = System.nanoTime();
        active = true;
        Thread.ofPlatform().name("Observer pulse").daemon().start(() -> {
            while (active) {
                try { Thread.sleep(5); } catch (InterruptedException e) { return; }
                long now = System.nanoTime(), delta = now - pulse;
                pulse = now;
                longest.accumulateAndGet(delta, Math::max);
            }
        });
    }
    void stop() { active = false; }
    void startSpawn() { spawnStart = System.nanoTime(); }
    void endSpawn() {
        if (spawnStart != 0) {
            long ns = System.nanoTime()-spawnStart;
            spawn += ns;
            burst += ns;
            handled++;
            spawnStart = 0;
            created++;
        }
    }
    void update(long ns) { tick += ns; }
    void swap(boolean begin) {
        if (begin) swapStart = System.nanoTime();
        else if (swapStart != 0) { swap += System.nanoTime()-swapStart; swapStart = 0; }
    }
    void next(int index, long now, long start) {
        long used = timed ? cpu.getCurrentThreadCpuTime() : -1;
        long gap = Math.max(now-pulse, longest.getAndSet(0));
        Pacing sync = sample();
        if (last != 0) frames.add(new Frame(index,(now-start)/1e6,(now-last)/1e6,
            render/1e6,swap/1e6,spawn/1e6,tick/1e6,timed ? (used-lastCpu)/1e6 : -1,gap/1e6,created,sync));
        render = swap = spawn = tick = created = 0;
        lastCpu = used;
        last = now;
        if (loads.isEmpty() || (now-start)/1e6 - loads.getLast().elapsedMs >= 500) {
            var rt = Runtime.getRuntime();
            loads.add(new Load((now-start)/1e6, rt.totalMemory()-rt.freeMemory(),
                os instanceof com.sun.management.OperatingSystemMXBean bean ? bean.getProcessCpuTime() : -1));
        }
    }
    void rendered() { if (last != 0) render = System.nanoTime()-last; }
    Map<String,Object> report() {
        List<long[]> host = new ArrayList<>();
        for (String name : List.of("observer-heartbeat.tsv.1","observer-heartbeat.tsv")) {
            Path path = Path.of(name);
            if (!Files.isRegularFile(path)) continue;
            try {
                if (Files.size(path) > 1100000) continue;
                long end = wall + (long)(frames.isEmpty() ? 0 : frames.getLast().elapsedMs);
                for (String line : Files.readAllLines(path)) {
                    String[] fields = line.split(" ");
                    if (fields.length != 2) continue;
                    long t = Long.parseLong(fields[0]);
                    if (t >= wall-1200 && t <= end+1200) host.add(new long[]{t-wall,Long.parseLong(fields[1])});
                }
            } catch (IOException | NumberFormatException ignored) {}
        }
        return Map.of("startEpochMs",wall,"load",loads,"host",host);
    }
}
