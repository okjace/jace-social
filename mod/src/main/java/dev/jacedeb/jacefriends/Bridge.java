package dev.jacedeb.jacefriends;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import net.minecraft.ChatFormatting;
import net.minecraft.client.Minecraft;
import net.minecraft.client.server.IntegratedServer;
import net.minecraft.network.chat.Component;
import net.minecraft.server.level.ServerPlayer;

import java.util.HashMap;
import java.util.Map;
import java.util.concurrent.ConcurrentLinkedQueue;

/**
 * The Minecraft Chat Bridge app for a world you host: its chat, joins and leaves go to a channel of one
 * of your Jace Social servers, and what's said in that channel shows up in the game (server: lib/bridge.ts,
 * signed in as you - you must be able to manage that server). Pick the server in Host world -> Chat bridge;
 * it runs while the world is hosted (not after Stop hosting).
 */
public final class Bridge {
	/** The Jace Social server whose bridge channel this world talks to (null: off). */
	public static volatile String serverId;
	public static volatile String serverName;
	private static volatile long after;           // the last channel message shown in the game
	private static volatile boolean polling;
	private static volatile String channel = "";
	private static int ticks;
	private static final ConcurrentLinkedQueue<JsonObject> OUT = new ConcurrentLinkedQueue<>();

	private Bridge() {}

	public static boolean on() {
		IntegratedServer sp = Minecraft.getInstance().getSingleplayerServer();
		return serverId != null && sp != null && sp.isPublished() && !JaceFriends.hostingStopped;
	}

	// --- from the world (server thread) -----------------------------------------------------------------

	public static void chat(ServerPlayer p, String text) {
		if (on() && text != null && !text.isBlank()) queue("chat", p, text);
	}

	public static void joined(ServerPlayer p) {
		if (on()) queue("join", p, "");
	}

	public static void left(ServerPlayer p) {
		if (on()) queue("leave", p, "");
	}

	private static void queue(String kind, ServerPlayer p, String text) {
		if (OUT.size() > 100) return;                // the bridge is down: don't pile up
		JsonObject o = new JsonObject();
		o.addProperty("kind", kind);
		o.addProperty("player", p.getName().getString());
		o.addProperty("uuid", p.getUUID().toString());
		o.addProperty("text", text.length() > 1000 ? text.substring(0, 1000) : text);
		OUT.add(o);
	}

	// --- every client tick ------------------------------------------------------------------------------

	public static void tick() {
		if (!on()) {
			after = 0;
			OUT.clear();
			return;
		}
		JsonObject next;
		while ((next = OUT.poll()) != null) {
			JsonObject body = next;
			Social.async(() -> Social.call("POST", "/api/v1/bridge", body, params(), true)).exceptionally(e -> null);
		}
		if (++ticks % 60 == 0 && !polling) poll();   // every 3 seconds
	}

	private static Map<String, String> params() {
		Map<String, String> p = new HashMap<>();
		p.put("server", serverId);
		if (after > 0) p.put("after", Long.toString(after));
		return p;
	}

	private static void poll() {
		polling = true;
		Social.async(() -> Social.call("GET", "/api/v1/bridge", null, params(), true)).whenComplete((r, err) -> {
			polling = false;
			if (err != null || r == null || !r.isJsonObject()) return;
			JsonObject o = r.getAsJsonObject();
			boolean first = after == 0;
			if (o.has("after")) after = o.get("after").getAsLong();
			if (o.has("channel")) channel = o.get("channel").getAsString();
			if (first || !o.has("messages")) return;   // (the first answer only says where to start)
			IntegratedServer sp = Minecraft.getInstance().getSingleplayerServer();
			if (sp == null) return;
			for (JsonElement e : o.getAsJsonArray("messages")) {
				JsonObject m = e.getAsJsonObject();
				Component line = Component.literal("[#" + channel + "] ").withStyle(ChatFormatting.GREEN)
						.append(Component.literal(Social.str(m, "name") + ": ").withStyle(ChatFormatting.AQUA))
						.append(Component.literal(Social.str(m, "text")).withStyle(ChatFormatting.WHITE));
				sp.execute(() -> sp.getPlayerList().broadcastSystemMessage(line, false));
			}
		});
	}
}
