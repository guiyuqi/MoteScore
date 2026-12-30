package dev.mcfx.observer.mixin;

import dev.mcfx.observer.Observer;
import net.minecraft.client.MinecraftClient;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(MinecraftClient.class)
abstract class BlitMixin {
    @Inject(method = "render", at = @At(value = "INVOKE",
        target = "Lnet/minecraft/client/gl/Framebuffer;blitToScreen()V"))
    private void blitBegin(CallbackInfo ci) { Observer.phase(0, 0); }
    @Inject(method = "render", at = @At(value = "INVOKE",
        target = "Lnet/minecraft/client/gl/Framebuffer;blitToScreen()V", shift = At.Shift.AFTER))
    private void blitEnd(CallbackInfo ci) { Observer.phase(1, 0); }

    @Inject(method = "render", at = @At(value = "INVOKE",
        target = "Lnet/minecraft/client/MinecraftClient;runTasks()V"))
    private void tasksBegin(CallbackInfo ci) { Observer.phase(10, 0); }
    @Inject(method = "render", at = @At(value = "INVOKE",
        target = "Lnet/minecraft/client/MinecraftClient;runTasks()V", shift = At.Shift.AFTER))
    private void tasksEnd(CallbackInfo ci) { Observer.phase(11, 0); }
}
