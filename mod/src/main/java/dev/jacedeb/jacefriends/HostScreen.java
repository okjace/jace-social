package dev.jacedeb.jacefriends;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.server.IntegratedServer;
import net.minecraft.network.chat.Component;
import net.minecraft.server.level.ServerPlayer;

import java.net.ServerSocket;
import java.util.ArrayList;
import java.util.List;

/** Host your singleplayer world for friends and choose what each of them can do. */
public class HostScreen extends Screen {
	private static final int ROW = 24;
	/** e4mc (or its fork e4all) gives a hosted world its public address. Either works; without one,
	 *  this screen says so instead of "Start hosting". */
	private final boolean tunnel = Compat.isModLoaded("e4mc") || Compat.isModLoaded("e4all");
	/** Let offline (non-premium) accounts join, like e4all's Online Mode switch - here for e4mc too.
	 *  Off unless turned on: with it on, anyone with the address can join under any name. Everyone then
	 *  gets an offline id (made from their name), so nobody has a friend's role: all get "Everyone else"
	 *  (Roles goes by id - an offline player can't claim a friend's role by using their name). */
	static boolean allowOffline = false;
	private final Screen parent;
	private final List<JsonObject> friends = new ArrayList<>();
	private String status = "Loading friends…";
	private int page;

	public HostScreen(Screen parent) {
		super(Component.literal("Host world"));
		this.parent = parent;
		Social.async(() -> {
			if (!Social.signedIn()) JaceFriends.startLive(Social.signIn());
			return Social.friends();
		}).whenComplete((d, err) -> Minecraft.getInstance().execute(() -> {
			// the servers you can manage, for the Chat bridge button
			Social.async(Social::servers).whenComplete((sv, e2) -> Minecraft.getInstance().execute(() -> {
				if (sv == null) return;
				bridgeServers.clear();
				for (JsonElement s : sv.getAsJsonArray("servers")) {
					String role = Social.str(s.getAsJsonObject(), "role");
					if (role.equals("owner") || role.equals("admin")) bridgeServers.add(s.getAsJsonObject());
				}
				rebuildWidgets();
			}));
			if (err != null) {
				status = FriendsScreen.cause(err);
			} else {
				for (JsonElement e : d.getAsJsonArray("friends")) friends.add(e.getAsJsonObject());
				friends.sort((a, b) -> Social.str(a, "name").compareToIgnoreCase(Social.str(b, "name")));
				status = "";
			}
			rebuildWidgets();
		}));
	}

	private int perPage() {
		return Math.max(1, (height - 64 - 88) / ROW);
	}

	/** Servers you can manage: the Chat bridge button picks one of them (Bridge.java). */
	private final List<JsonObject> bridgeServers = new ArrayList<>();

	@Override
	protected void init() {
		int cx = width / 2;
		int right = cx + 154;
		addRenderableWidget(roleButton("default", "Everyone else", right - 80, 36));

		int per = perPage();
		page = Math.min(page, Math.max(0, (friends.size() - 1) / per));
		int y = 64;
		for (int i = page * per; i < Math.min(friends.size(), (page + 1) * per); i++) {
			JsonObject f = friends.get(i);
			addRenderableWidget(roleButton(Social.str(f, "uuid"), Social.str(f, "name"), right - 80, y));
			y += ROW;
		}

		int by = height - 28;
		// the Minecraft Chat Bridge app: this world's chat <-> a channel of one of your servers
		addRenderableWidget(Button.builder(Component.literal(Bridge.serverId == null ? "Chat bridge: Off" : "Chat bridge: " + Bridge.serverName), b -> {
			int at = -1;
			for (int i = 0; i < bridgeServers.size(); i++) if (Social.str(bridgeServers.get(i), "id").equals(Bridge.serverId)) at = i;
			if (at + 1 < bridgeServers.size()) {
				JsonObject next = bridgeServers.get(at + 1);
				Bridge.serverName = Social.str(next, "name");
				Bridge.serverId = Social.str(next, "id");
				status = "Chat in this world goes to " + Bridge.serverName + "'s bridge channel and back (add the Minecraft Chat Bridge app there)";
			} else {
				Bridge.serverId = null;
				Bridge.serverName = null;
				status = "";
			}
			rebuildWidgets();
		}).bounds(cx - 154, by - 48, 308, 20).build()).active = !bridgeServers.isEmpty() || Bridge.serverId != null;
		// permission menus (they explain what to install if LuckPerms / WorldEdit are missing)
		addRenderableWidget(Button.builder(Component.literal(Perms.luckPerms() ? "LuckPerms…" : "Permissions…"), b -> Compat.setScreen(new LuckPermsScreen(this)))
				.bounds(cx - 154, by - 24, 100, 20).build());
		addRenderableWidget(Button.builder(Component.literal("WorldEdit…"), b -> Compat.setScreen(new WorldEditScreen(this)))
				.bounds(cx - 50, by - 24, 100, 20).build());
		IntegratedServer sp = minecraft.getSingleplayerServer();
		if (sp != null && sp.isPublished() && !JaceFriends.hostingStopped) {
			addRenderableWidget(Button.builder(Component.literal("Stop hosting"), b -> {
				JaceFriends.stopHosting(sp);
				status = "Stopped hosting - you're still in your world";
				rebuildWidgets();
			}).bounds(cx - 154, by, 110, 20).build());
		} else if (sp != null && tunnel) {
			addRenderableWidget(Button.builder(Component.literal("Start hosting"), b -> host()).bounds(cx - 154, by, 110, 20).build());
			addRenderableWidget(Button.builder(Component.literal(allowOffline ? "Offline accounts: On" : "Offline accounts: Off"), b -> {
				allowOffline = !allowOffline;
				rebuildWidgets();
			}).bounds(cx + 54, by - 24, 100, 20).build());
		}
		if (friends.size() > per) {
			addRenderableWidget(Button.builder(Component.literal("<"), b -> { page--; rebuildWidgets(); })
					.bounds(cx + 2, by, 20, 20).build()).active = page > 0;
			addRenderableWidget(Button.builder(Component.literal(">"), b -> { page++; rebuildWidgets(); })
					.bounds(cx + 24, by, 20, 20).build()).active = (page + 1) * per < friends.size();
		}
		addRenderableWidget(Button.builder(Component.literal("Done"), b -> onClose()).bounds(cx + 74, by, 80, 20).build());
	}

	private Button roleButton(String uuid, String name, int x, int y) {
		Roles.Role role = Roles.of(uuid);
		return Button.builder(Component.literal(role.label), b -> {
			Roles.set(uuid, role.next());
			reapply(name);
			rebuildWidgets();
		}).bounds(x, y, 80, 20).build();
	}

	/** If that friend is already in the world, give them the new role now. */
	private void reapply(String name) {
		IntegratedServer sp = minecraft.getSingleplayerServer();
		if (sp == null || !sp.isPublished()) return;
		sp.execute(() -> {
			for (ServerPlayer p : sp.getPlayerList().getPlayers()) {
				if (name.equals("Everyone else") || p.getName().getString().equalsIgnoreCase(name)) Roles.apply(sp, p, false);
			}
		});
	}

	private void host() {
		IntegratedServer sp = minecraft.getSingleplayerServer();
		if (sp == null) return;
		int port;
		try (ServerSocket s = new ServerSocket(0)) {
			port = s.getLocalPort();
		} catch (Exception e) {
			port = 25565;
		}
		// offline accounts: no Minecraft account check for people joining (set before the world opens)
		sp.setUsesAuthentication(!allowOffline);
		boolean opened = sp.isPublished() ? JaceFriends.hostAgain(sp, port) : Compat.publishLan(sp, port);
		status = opened ? "World opened! Waiting for its public address…" : "Couldn't open the world";
		rebuildWidgets();
	}

	//? if >=26.1 {
	@Override
	public void extractRenderState(net.minecraft.client.gui.GuiGraphicsExtractor g, int mouseX, int mouseY, float delta) {
		super.extractRenderState(g, mouseX, mouseY, delta);
		drawContent(new Draw(g));
	}
	//?} else {
	/*@Override
	public void render(net.minecraft.client.gui.GuiGraphics g, int mouseX, int mouseY, float delta) {
		//? if <1.20.2
		/^renderBackground(g);^/
		super.render(g, mouseX, mouseY, delta);
		drawContent(new Draw(g));
	}
	*///?}

	private void drawContent(Draw g) {
		int cx = width / 2;
		int left = cx - 154;
		g.text(font, title.getString(), cx - font.width(title.getString()) / 2, 10, 0xFFFFFFFF);
		String top = status;
		IntegratedServer sp = minecraft.getSingleplayerServer();
		boolean hosting = sp != null && sp.isPublished() && !JaceFriends.hostingStopped;
		if (top.isEmpty() || hosting) {
			top = hosting
					? (JaceFriends.hostingAddress != null ? "Hosting at " + JaceFriends.hostingAddress + " - friends click Join" : "Hosting - getting an address…")
					: !tunnel ? "Hosting needs the e4mc mod (Jace Launcher adds it with Jace Social)"
					: allowOffline ? "Offline accounts on: anyone with the address joins, as Everyone else"
					: "Choose what friends can do, then start hosting";
		}
		g.text(font, top, cx - font.width(top) / 2, 22, 0xFFA0A6B0);
		g.text(font, "Everyone else", left, 42, 0xFFFFFFFF);
		int per = perPage();
		int y = 64;
		for (int i = page * per; i < Math.min(friends.size(), (page + 1) * per); i++) {
			g.text(font, Social.str(friends.get(i), "name"), left, y + 6, 0xFFFFFFFF);
			y += ROW;
		}
	}

	@Override
	public void onClose() {
		Compat.setScreen(parent);
	}
}
