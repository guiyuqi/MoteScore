package dev.mcfx.observer;

import dev.mcfx.observer.mixin.ConnectionAccess;
import io.netty.buffer.ByteBuf;
import io.netty.channel.ChannelHandlerContext;
import io.netty.channel.ChannelInboundHandlerAdapter;
import io.netty.channel.ChannelPipeline;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ConcurrentMap;

/** Only installed in a timed, opt-in session on the dedicated lab channel.
 * Count particle frame lengths before decompression. No buffers or payloads
 * are retained, and no read index, write or flush operation is changed. */
final class DeliveryMeter extends ChannelInboundHandlerAdapter {
    record Wire(int packets, long bytes) {}
    record Sample(Long bytes, Double spawnMs, int handlers) {}
    private final ConcurrentMap<String, Wire> totals = new ConcurrentHashMap<>();
    private ChannelPipeline pipeline;
    private boolean compression, collecting;
    private long bytes;
    private int packets;

    DeliveryMeter() {
        var connection = (ConnectionAccess)(Object)Observer.mc().getNetworkHandler().getConnection();
        var pipe = connection.mcfxChannel().pipeline();
        if (pipe.get("splitter") == null) return;
        compression = pipe.get("decompress") != null;
        pipe.addAfter("splitter", null, this);
        pipeline = pipe;
    }

    @Override public void channelRead(ChannelHandlerContext context, Object message) {
        if (collecting && message instanceof ByteBuf buf) {
            int index = buf.readerIndex();
            int length = buf.readableBytes();
            // Protocol 1.21.8. Only count uncompressed ParticleS2CPackets.
            // A nonzero uncompressed-length field or an unknown codec yields
            // an unavailable byte sample if the handler totals disagree.
            if (length > (compression ? 1 : 0) && (!compression || buf.getUnsignedByte(index++) == 0)
                    && buf.getUnsignedByte(index) == 0x29) {
                packets++;
                bytes += length + (length < 128 ? 1 : length < 16384 ? 2 : 3);
            }
        }
        context.fireChannelRead(message);
    }

    // Both this callback and channelRead run on the connection's Netty loop.
    void marker(String key) {
        if (key.equals("-1")) collecting = true;
        else if (collecting && totals.size() < 2400) totals.putIfAbsent(key, new Wire(packets, bytes));
        bytes = 0;
        packets = 0;
    }

    Sample closeTick(String key, int received, FrameMeter meter, boolean receiveOnly) {
        var row = totals.remove(key);
        Long wire = pipeline != null && row != null && row.packets == received ? row.bytes : null;
        var sample = new Sample(wire, receiveOnly ? null : meter.burst / 1e6, meter.handled);
        meter.burst = meter.handled = 0;
        return sample;
    }

    void stop() {
        if (pipeline != null && pipeline.context(this) != null) pipeline.remove(this);
    }
}
