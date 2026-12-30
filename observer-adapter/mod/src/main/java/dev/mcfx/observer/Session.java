package dev.mcfx.observer;

import java.awt.image.BufferedImage;
import java.io.ByteArrayOutputStream;
import java.util.*;
import java.util.concurrent.ConcurrentHashMap;
import javax.imageio.ImageIO;
import net.minecraft.client.particle.*;
import net.minecraft.client.util.ScreenshotRecorder;
import net.minecraft.network.packet.s2c.play.ParticleS2CPacket;
import static dev.mcfx.observer.Observer.mc;

final class Session {
    record Plan(String id, String mode, int length, Set<Integer> shots, Boolean calibrate, String treatment, Boolean transport) {}
    record Batch(int tick, List<ParticleS2CPacket> packets) {}
    record Fence(int tick, int packets, int requested, double elapsedMs, double networkMs, double queueMs, long gcMs, long gcCount,
                 DeliveryMeter.Sample delivery) {}
    record Sample(int tick, double updateMs, int alive, Map<String,Integer> layers, int pending, int evicted) {}


    // Cumulative VM counters let us correlate adjacent main-thread markers.
    // Collection time includes collector work and does not prove a stop-the-world pause.
    final List<java.lang.management.GarbageCollectorMXBean> collectors =
        java.lang.management.ManagementFactory.getGarbageCollectorMXBeans();
    final Calibration calibration;
    final Plan plan;
    final boolean exact, previousHud;
    final String prefix;
    final int width, height;
    final long deadline;
    final Map<Integer,byte[]> images = new ConcurrentHashMap<>();
    final Map<String,Long> arrivals = new ConcurrentHashMap<>();
    final List<Fence> fences = new ArrayList<>();
    final List<Sample> samples = new ArrayList<>();
    final TransportMeter transport;
    final DeliveryMeter delivery;
    final FrameMeter meter = new FrameMeter();
    final List<Batch> tape;
    final boolean local, receive, record;
    final Deque<Batch> ready = new ArrayDeque<>();
    List<ParticleS2CPacket> buffer = new ArrayList<>();
    long tickStart, start;
    int packets, requested, evicted, buffered, rendering = -1;
    boolean replaying, active = true;
    volatile String error = "";

    Session(Plan plan, Session previous) {
        if (!plan.id.matches("[0-9a-f]{16}") || !Set.of("exact","live").contains(plan.mode)
                || plan.length < 1 || plan.length > 2400 || plan.shots.size() > 32
                || plan.shots.stream().anyMatch(t -> t < 0 || t >= plan.length)
                || (plan.mode.equals("live") && !plan.shots.isEmpty()) || !inLab())
            throw new IllegalArgumentException();
        this.plan = plan;
        prefix = "MCFX|" + plan.id + "|";
        exact = plan.mode.equals("exact");
        local = "local".equals(plan.treatment);
        receive = "receive".equals(plan.treatment);
        record = "record".equals(plan.treatment);
        if (plan.treatment != null && (exact || !(local || record || receive))) throw new IllegalArgumentException();
        if (local && (previous == null || !previous.complete() || previous.tape.size() != plan.length))
            throw new IllegalArgumentException("record a matching take first");
        tape = local ? previous.tape : new ArrayList<>();
        calibration = exact && Boolean.TRUE.equals(plan.calibrate) ? new Calibration() : null;
        width = mc().getWindow().getFramebufferWidth();
        height = mc().getWindow().getFramebufferHeight();
        deadline = System.nanoTime() + (30L + plan.length / 5) * 1_000_000_000L;
        transport = !exact && !local && Boolean.TRUE.equals(plan.transport) ? new TransportMeter() : null;
        delivery = transport == null ? null : new DeliveryMeter();
        previousHud = mc().options.hudHidden;
        mc().options.hudHidden = true;
        mc().particleManager.setWorld(mc().world); // Empty vanilla queues, including pending and emitters.
    }

    static boolean inLab() {
        var server = mc().getCurrentServerEntry();
        return server != null && server.address.equals("127.0.0.1:25567") && mc().world != null
            && mc().player != null && mc().player.getName().getString().equals("MCFXObserver")
            && mc().currentScreen == null && !mc().getWindow().isMinimized();
    }

    void stop(String reason) {
        active = false;
        meter.stop();
        if (transport != null) transport.stop();
        if (delivery != null) delivery.stop();
        error = reason;
        mc().options.hudHidden = previousHud;
        ready.clear();
        buffer.clear();
    }

    boolean complete() { return !active && error.isEmpty() && images.size() == plan.shots.size(); }

    Map<String,Object> status() {
        return Map.of("id", plan.id, "received", fences.size(), "samples", samples.size(), "error", error,
            "state", !error.isEmpty() ? "error" : complete() ? "done" : active ? "running" : "encoding");
    }

    Map<String,Object> result() {
        Map<String,Object> result = new HashMap<>(Map.of("calibration", calibration == null ? Map.of() : calibration.traces, "plan", plan, "fences", fences, "samples", samples, "frames", meter.frames,
            "width", width, "height", height, "maxFps", mc().options.getMaxFps().getValue(),
            "vsync", mc().options.getEnableVsync().getValue(), "particles", mc().options.getParticles().getValue().toString()));
        if (Observer.PACING) {
            var window = mc().getWindow();
            result.put("pacing", Map.of("version", 1, "fullscreen", window.isFullscreen(),
                "refreshHz", window.getRefreshRate()));
        }
        if (!exact) {
            var diagnostics = meter.report();
            result.put("diagnostics",diagnostics);
            if (transport != null)
                result.put("transport",transport.report((long)diagnostics.get("startEpochMs")));
        }
        return result;
    }

    boolean packet(ParticleS2CPacket p) {
        if (local && !replaying) return true;
        if ((replaying && exact) || start == 0 || fences.size() == plan.length) return false;
        packets++;
        requested += Math.max(1, p.getCount());
        if (receive) return true;
        if (!exact) meter.startSpawn();
        if (!exact && !record) return false;
        if (++buffered > 500_000) {
            stop("particle packet backlog");
            return false;
        }
        buffer.add(p);
        return exact;
    }

    boolean fence(String text) {
        if (!text.startsWith(prefix)) return false;
        String seq = text.substring(prefix.length());
        if (start == 0 && seq.equals("-1")) {
            start = System.nanoTime();
            if (!exact) meter.start();
            if (transport != null) transport.start(start);
        } else if (start == 0 || !seq.equals(String.valueOf(fences.size())) || fences.size() >= plan.length) {
            stop("unexpected server fence " + seq + " at " + fences.size());
        } else {
            int tick = fences.size();
            long handled = System.nanoTime();
            Long net = arrivals.get(seq);
            long gcMs = 0, gcCount = 0;
            for (var gc : collectors) {
                long count = gc.getCollectionCount(), time = gc.getCollectionTime();
                if (count < 0 || time < 0) { gcCount = gcMs = -1; break; }
                gcCount += count;
                gcMs += time;
            }
            fences.add(new Fence(tick, packets, requested, (handled-start)/1e6,
                net == null ? -1 : (net-start)/1e6, net == null ? -1 : (handled-net)/1e6, gcMs, gcCount,
                delivery == null ? null : delivery.closeTick(seq, packets, meter, receive)));
            packets = requested = 0;
            if (exact || record) {
                var batch = new Batch(tick, buffer);
                if (exact) ready.add(batch); else tape.add(batch);
                buffer = new ArrayList<>();
            }
        }
        return true;
    }

    void beforeRender() {
        long now = System.nanoTime();
        if (!inLab() || width != mc().getWindow().getFramebufferWidth()
                || height != mc().getWindow().getFramebufferHeight() || now > deadline) {
            stop("lab disconnected, window changed, GUI open or timeout");
            return;
        }
        if (local && start == 0) { fence(prefix+"-1"); now = System.nanoTime(); }
        if (start == 0) return;
        if (!exact) {
            meter.next(fences.size()-1, now, start);
            if (local) {
                replaying = true;
                try {
                    while (fences.size() < tape.size() && (now-start)/50_000_000L > fences.size()) {
                        var batch = tape.get(fences.size());
                        for (var packet : batch.packets) mc().getNetworkHandler().onParticle(packet);
                        fence(prefix+batch.tick);
                    }
                } finally { replaying = false; }
            }
            return;
        }
        Batch batch = ready.poll();
        if (batch == null) return;
        rendering = batch.tick;
        buffered -= batch.packets.size();
        replaying = true;
        try {
            var handler = mc().getNetworkHandler();
            for (var packet : batch.packets) {
                if (calibration != null) calibration.packetKind = net.minecraft.registry.Registries.PARTICLE_TYPE
                    .getId(packet.getParameters().getType()).toString();
                handler.onParticle(packet);
            }
            if (calibration != null) calibration.packetKind = null;
            mc().particleManager.tick();
        } finally {
            replaying = false;
        }
    }

    void onTick(Map<ParticleTextureSheet,Queue<Particle>> layers, int pending) {
        if (start == 0 || (exact && !replaying)) return;
        long elapsed = System.nanoTime()-tickStart;
        if (!exact) meter.update(elapsed);
        double updateMs = elapsed/1e6;
        Map<String,Integer> counts = new TreeMap<>();
        int alive = 0;
        if (calibration != null) calibration.tick(rendering, layers);
        for (var layer : layers.entrySet()) {
            int n = exact ? (int) layer.getValue().stream().filter(Particle::isAlive).count() : layer.getValue().size();
            counts.put(layer.getKey().name(), n);
            alive += n;
        }
        samples.add(new Sample(exact ? rendering : fences.size()-1, updateMs, alive, counts, pending, evicted));
        evicted = 0;
    }

    void afterRender() {
        if (exact && rendering >= 0) {
            int tick = rendering;
            rendering = -1;
            if (plan.shots.contains(tick)) capture(tick);
            if (tick + 1 == plan.length) stop(error);
        } else if (!exact) {
            meter.rendered();
            if (fences.size() == plan.length) stop("");
        }
    }

    private void capture(int tick) {
        ScreenshotRecorder.takeScreenshot(mc().getFramebuffer(), image -> {
            try (image; var out = new ByteArrayOutputStream()) {
                var rgb = new BufferedImage(width, height, BufferedImage.TYPE_INT_RGB);
                rgb.setRGB(0, 0, width, height, image.copyPixelsArgb(), 0, width);
                ImageIO.write(rgb, "png", out);
                images.put(tick, out.toByteArray());
            } catch (Exception e) {
                error = "PNG readback failed at " + tick;
            }
        });
    }
}
