package dev.jacedeb.jacefriends.mixin;

import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * The Minecraft Chat Bridge (Bridge.java) in a world you host: every chat message, and players leaving,
 * on their way to the bridge channel. (Joins: JaceFriends.onPlayerJoin.)
 */
@Mixin(net.minecraft.server.players.PlayerList.class)
public abstract class BridgeChatMixin {
	@Inject(method = "broadcastChatMessage(Lnet/minecraft/network/chat/PlayerChatMessage;Lnet/minecraft/server/level/ServerPlayer;Lnet/minecraft/network/chat/ChatType$Bound;)V", at = @At("HEAD"))
	private void jacefriends$bridgeChat(net.minecraft.network.chat.PlayerChatMessage message, net.minecraft.server.level.ServerPlayer player,
										net.minecraft.network.chat.ChatType.Bound type, CallbackInfo ci) {
		dev.jacedeb.jacefriends.Bridge.chat(player, message.signedContent());
	}

	@Inject(method = "remove(Lnet/minecraft/server/level/ServerPlayer;)V", at = @At("HEAD"))
	private void jacefriends$bridgeLeave(net.minecraft.server.level.ServerPlayer player, CallbackInfo ci) {
		dev.jacedeb.jacefriends.Bridge.left(player);
	}
}
