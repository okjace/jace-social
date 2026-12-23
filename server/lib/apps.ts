// Apps: things Jace Social adds to a server, found in Discovery -> Apps and installed by someone who can
// manage the server (supabase/023_discovery.sql server_apps). Made by Jace Social, so they're Verified.
export type AppInfo = {
  id: "minecraft-bridge" | "minecraft-status"; name: string; icon: string; summary: string; description: string;
  tags: string[]; official: true;
};

export const APPS: AppInfo[] = [
  {
    id: "minecraft-bridge", name: "Minecraft Chat Bridge", icon: "🌉", official: true, tags: ["minecraft", "smp", "community"],
    summary: "Your Minecraft server's chat in a channel, and the channel's chat in Minecraft.",
    description: "Pick a channel: everything said in your Minecraft server shows up there (with who joined and left), and messages sent in the channel show up in the game. Runs through the Jace Social mod on the server, or in a world you host.",
  },
  {
    id: "minecraft-status", name: "Minecraft Server Status", icon: "📡", official: true, tags: ["minecraft", "smp"],
    summary: "Shows if your Minecraft server is online, who's playing, and a Join button.",
    description: "Link your Minecraft server's address to a channel: the top of the channel shows whether it's online, the version, the player count and who's on, with a button to join. Checked every minute.",
  },
];

export const appById = (id: string) => APPS.find((a) => a.id === id) ?? null;
