package dev.mcfx.observer;

import com.google.gson.*;
import com.sun.net.httpserver.*;
import java.io.*;
import java.net.*;
import java.nio.file.*;
import java.security.MessageDigest;
import java.util.*;
import java.util.concurrent.*;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.MinecraftClient;
import net.minecraft.client.particle.*;
import net.minecraft.network.packet.s2c.play.ParticleS2CPacket;

import static java.nio.charset.StandardCharsets.UTF_8;

/** Single local job. All changes to game state run on the Minecraft thread. */
public final class Observer implements ClientModInitializer {
    static final Gson JSON = new Gson();
    static final MinecraftClient mc() { return MinecraftClient.getInstance(); }
    private static volatile Session job;
    private static boolean enabled;
    private byte[] bearer;

    @Override public void onInitializeClient() {
        Path file = FabricLoader.getInstance().getConfigDir().resolve("mcfx-observer.token");
        try {
            if (!Files.isRegularFile(file)) return;
            String token = Files.readString(file).strip();
            if (!token.matches("[a-f0-9]{64}")) return;
            bearer = ("Bearer " + token).getBytes(UTF_8);
            HttpServer http = HttpServer.create(new InetSocketAddress("127.0.0.1", 38272), 4);
            http.createContext("/", this::handle);
            http.start();
            enabled = true;
            Runtime.getRuntime().addShutdownHook(new Thread(() -> http.stop(0)));
        } catch (IOException e) {
            System.err.println("MCFX Observer disabled: " + e.getMessage());
        }
    }

    private void handle(HttpExchange exchange) throws IOException {
        try (exchange) {
            String auth = exchange.getRequestHeaders().getFirst("Authorization");
            if (auth == null || !MessageDigest.isEqual(bearer, auth.getBytes(UTF_8))) {
                exchange.sendResponseHeaders(401, -1);
                return;
            }
            String route = exchange.getRequestMethod() + " " + exchange.getRequestURI().getPath();
            String body = new String(exchange.getRequestBody().readNBytes(4097), UTF_8);
            byte[] bytes;
            int status = 200;
            try {
                Object response = CompletableFuture.supplyAsync(() -> request(route, body), mc()).get(8, TimeUnit.SECONDS);
                if (response instanceof byte[] png) {
                    exchange.getResponseHeaders().set("Content-Type", "image/png");
                    bytes = png;
                } else {
                    exchange.getResponseHeaders().set("Content-Type", "application/json");
                    bytes = JSON.toJson(response).getBytes(UTF_8);
                }
            } catch (Exception e) {
                status = 400;
                bytes = "invalid request or observer unavailable".getBytes(UTF_8);
            }
            exchange.sendResponseHeaders(status, bytes.length);
            exchange.getResponseBody().write(bytes);
        }
    }

    private static Object request(String route, String body) {
        if (route.equals("POST /terrain")) {
            if (job != null && job.active) throw new IllegalStateException();
            return Terrain.scan(JSON.fromJson(body, Terrain.class));
        }
        if (route.equals("POST /arm")) {
            if (job != null && job.active) throw new IllegalStateException();
            job = new Session(JSON.fromJson(body, Session.Plan.class), job);
        } else if (route.equals("POST /abort")) {
            if (job != null && job.active) job.stop("aborted");
        } else if (route.equals("GET /result") && job != null && job.complete()) {
            return job.result();
        } else if (route.matches("GET /frame/[0-9]{1,4}") && job != null && job.complete()) {
            return Objects.requireNonNull(job.images.get(Integer.parseInt(route.substring(11))));
        } else if (!route.equals("GET /status")) throw new IllegalArgumentException();
        return job == null ? Map.of("state", "idle") : job.status();
    }

    public static void birth(Particle particle) {
        if (exact() && job.calibration != null) job.calibration.spawn(particle, job.rendering);
    }

    public static boolean active() { return job != null && job.active; }
    static final boolean PACING = Boolean.getBoolean("mcfx.pacing");
    public static void phase(int stage, int cap) {
        if (PACING && active() && !job.exact) job.meter.mark(stage, cap);
    }
    public static void swap(boolean begin) { if (active() && !job.exact) job.meter.swap(begin); }
    public static void created() { if (active() && !job.exact) job.meter.endSpawn(); }
    public static boolean exact() { return job != null && job.active && job.exact; }
    public static void eviction() { job.evicted++; }
    public static boolean packet(ParticleS2CPacket p) {
        return job != null && job.active && job.packet(p);
    }
    // Netty thread only writes into this session's bounded timestamp map.
    public static void received(String text, long now) {
        Session s = job;
        if (s != null && text.startsWith(s.prefix)) {
            String key = text.substring(s.prefix.length());
            if (key.matches("-1|[0-9]{1,4}") && s.arrivals.size() <= s.plan.length()
                    && s.arrivals.putIfAbsent(key, now) == null && s.delivery != null)
                s.delivery.marker(key);
        }
    }
    public static boolean fence(String text) {
        return job != null && job.active && job.fence(text);
    }
    public static boolean beforeTick() {
        if (exact() && !job.replaying) return true;
        if (job != null && job.active) job.tickStart = System.nanoTime();
        return false;
    }
    public static void afterTick(Map<ParticleTextureSheet, Queue<Particle>> layers, int pending) {
        if (job != null && job.active) job.onTick(layers, pending);
    }
    public static void beforeRender() {
        // Joining or restoring a minimized window can re-grab the desktop pointer.
        // Only the token-enabled lab observer is a passive camera.
        if (enabled && mc().mouse.isCursorLocked() && Session.inLab()) mc().mouse.unlockCursor();
        if (job != null && job.active) job.beforeRender();
    }
    public static void afterRender() {
        if (job != null && job.active) job.afterRender();
    }
}
