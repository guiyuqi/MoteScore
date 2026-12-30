package mcfx.lab;

import java.lang.instrument.*;
import java.security.ProtectionDomain;
import org.objectweb.asm.*;

/** Only for the hash-checked, dedicated Java 1.21.8 lab. Descriptors from local Yarn mappings. */
public final class LabAgent implements ClassFileTransformer {
    public static void premain(String args, Instrumentation api) {
        Trace.begin();
        api.addTransformer(new LabAgent());
    }

    @Override public byte[] transform(ClassLoader loader, String owner, Class<?> cls,
            ProtectionDomain domain, byte[] bytes) {
        if (owner == null) return null;
        String target = switch (owner) {
            case "net/minecraft/server/MinecraftServer" -> "(Ljava/util/function/BooleanSupplier;)V";
            case "amt" -> "()V"; // CommandFunctionManager.tick
            case "apf" -> "(Lek;Lmc;Lfis;Lfis;FIZLjava/util/Collection;)I"; // ParticleCommand.execute
            case "wd" -> "(Lzw;Lio/netty/channel/ChannelFutureListener;Z)V"; // ClientConnection
            default -> null;
        };
        if (target == null) return null;
        ClassReader cr = new ClassReader(bytes);
        ClassWriter cw = new ClassWriter(cr, ClassWriter.COMPUTE_MAXS);
        cr.accept(new ClassVisitor(Opcodes.ASM9,cw) {
            @Override public MethodVisitor visitMethod(int flags, String method, String desc,
                    String signature, String[] exceptions) {
                MethodVisitor mv = super.visitMethod(flags,method,desc,signature,exceptions);
                boolean server = owner.equals("net/minecraft/server/MinecraftServer");
                boolean saving = server && method.equals("bD") && desc.equals("()V");
                // Vanilla 1.21.8 tickChildren. Use the existing profiler section
                // boundaries so we include *all* dimensions and all connections.
                if (server && method.equals("c") && desc.equals(target) && Boolean.getBoolean("mcfx.phases")) {
                    return new MethodVisitor(Opcodes.ASM9,mv) {
                        void stage(int n) {
                            super.visitIntInsn(Opcodes.BIPUSH,n);
                            super.visitMethodInsn(Opcodes.INVOKESTATIC,"mcfx/lab/Trace","stage","(I)V",false);
                        }
                        @Override public void visitLdcInsn(Object constant) {
                            if (constant instanceof String section) {
                                int id = switch (section) {
                                    case "commandFunctions" -> 1;
                                    case "levels" -> 2;
                                    case "connection" -> 3;
                                    case "players" -> 4;
                                    case "server gui refresh" -> 5;
                                    case "send chunks" -> 6;
                                    default -> 0;
                                };
                                if (id != 0) stage(id);
                            }
                            super.visitLdcInsn(constant);
                        }
                        @Override public void visitInsn(int op) {
                            if (op == Opcodes.RETURN) stage(7);
                            super.visitInsn(op);
                        }
                    };
                }
                // The top-level data pack function enclosing the lab marker has
                // a distinct entry point from its nested sample.mcfunction.
                boolean entry = owner.equals("amt") && method.equals("a") && desc.equals("(Lib;Lek;)V");
                if (!saving && !entry && !desc.equals(target)) return mv;
                String hook = switch(owner) {
                    case "wd" -> method.equals("b") ? "enqueue" : method.equals("c") ? "write" : null;
                    case "amt" -> entry ? "entry" : method.equals("b") ? "functions" : null;
                    case "apf" -> method.equals("a") ? "particle" : null;
                    default -> saving ? "save" : method.equals("a") ? "tick" : null;
                };
                if (hook == null) return mv;
                return new MethodVisitor(Opcodes.ASM9,mv) {
                    void call(String name) {
                        boolean packet = owner.equals("wd");
                        if (packet) super.visitVarInsn(Opcodes.ALOAD,1);
                        super.visitMethodInsn(Opcodes.INVOKESTATIC,"mcfx/lab/Trace",name,
                            packet ? "(Ljava/lang/Object;)V" : "()V",false);
                    }
                    @Override public void visitCode() {
                        super.visitCode();
                        if (hook.equals("tick")) {
                            // U is the server's remaining autosave countdown in 1.21.8.
                            super.visitVarInsn(Opcodes.ALOAD,0);
                            super.visitFieldInsn(Opcodes.GETFIELD,owner,"U","I");
                            super.visitMethodInsn(Opcodes.INVOKESTATIC,"mcfx/lab/Trace","tick","(I)V",false);
                        } else if (!hook.equals("write")) call(hook);
                    }
                    @Override public void visitMethodInsn(int opcode, String type, String name, String desc, boolean itf) {
                        boolean write = hook.equals("write") && type.equals("io/netty/channel/Channel")
                                && (name.equals("write") || name.equals("writeAndFlush"));
                        // With no game callback, vanilla supplies voidPromise. Only the
                        // identified timing packet needs an observable promise.
                        if (write && desc.contains("Lio/netty/channel/ChannelPromise;")) {
                            super.visitVarInsn(Opcodes.ALOAD,1);
                            super.visitMethodInsn(Opcodes.INVOKESTATIC,"mcfx/lab/Trace","promise",
                                "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",false);
                            super.visitTypeInsn(Opcodes.CHECKCAST,"io/netty/channel/ChannelPromise");
                        }
                        super.visitMethodInsn(opcode,type,name,desc,itf);
                        if (write) {
                            super.visitInsn(Opcodes.DUP);
                            super.visitVarInsn(Opcodes.ALOAD,1);
                            super.visitMethodInsn(Opcodes.INVOKESTATIC,"mcfx/lab/Trace","write",
                                "(Ljava/lang/Object;Ljava/lang/Object;)V",false);
                        }
                    }
                    @Override public void visitInsn(int opcode) {
                        if (opcode==Opcodes.RETURN || opcode==Opcodes.IRETURN) {

                            if (hook.equals("particle") || hook.equals("tick") || hook.equals("save")) call(hook+"End");
                        }
                        super.visitInsn(opcode);
                    }
                };
            }
        },0);
        return cw.toByteArray();
    }
}
