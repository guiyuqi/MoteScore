package dev.mcfx.observer.mixin;

import com.mojang.blaze3d.systems.RenderSystem;
import dev.mcfx.observer.Observer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Instrument the calls made by the dedicated 1.21.8 observer without
 * replacing, throttling or inserting a synchronisation point in the game. */
@Mixin(value = RenderSystem.class, remap = false)
abstract class PacingMixin {
    @Inject(method = "pollEvents", at = @At("HEAD"))
    private static void pollBegin(CallbackInfo ci) { Observer.phase(2, 0); }
    @Inject(method = "pollEvents", at = @At("RETURN"))
    private static void pollEnd(CallbackInfo ci) { Observer.phase(3, 0); }

    @Inject(method = "flipFrame", at = @At(value = "INVOKE",
        target = "Lorg/lwjgl/glfw/GLFW;glfwSwapBuffers(J)V"))
    private static void submitBegin(CallbackInfo ci) { Observer.phase(4, 0); }
    @Inject(method = "flipFrame", at = @At(value = "INVOKE",
        target = "Lorg/lwjgl/glfw/GLFW;glfwSwapBuffers(J)V", shift = At.Shift.AFTER))
    private static void submitEnd(CallbackInfo ci) { Observer.phase(5, 0); }

    @Inject(method = "limitDisplayFPS", at = @At("HEAD"))
    private static void limitBegin(int cap, CallbackInfo ci) { Observer.phase(8, cap); }
    @Inject(method = "limitDisplayFPS", at = @At("RETURN"))
    private static void limitEnd(int cap, CallbackInfo ci) { Observer.phase(9, cap); }
}
