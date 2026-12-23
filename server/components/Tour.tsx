"use client";
// The welcome tour: the whole screen, animated, in two parts.
//  1. Before you're signed in (instead of a plain sign-in screen): what Jace Social is, a theme to try,
//     then "Add your account" - the sign-in buttons (the `account` panel from SocialApp's SignIn).
//  2. Right after every sign-in (also adding an account): your picture and name, friends, the official
//     Jace Social server, Discover and themes, and you're set. Shown each time you sign in, even if you've
//     seen it before (startTourAfterSignIn() marks it; tourAfterSignIn() reads it once).
import { useEffect, useState, type ReactNode } from "react";
import { api, type Me, type Settings } from "@/lib/client";
import { applySettings, THEME_NAMES } from "@/lib/theme";
import { AddFriendForm } from "./AddFriend";
import { Avatar } from "./ui";

type Err = (m: string) => void;
const CONTINUE = "jace_social_tour_continue";
const PENDING_LOOK = "jace_social_pending_look";

/** Call when someone starts signing in: the second part of the tour shows once they're in. */
export function startTourAfterSignIn() { try { localStorage.setItem(CONTINUE, "1"); } catch { /* fine */ } }
/** Did someone just sign in? (true once) */
export function tourAfterSignIn() {
  try { const v = localStorage.getItem(CONTINUE) === "1"; localStorage.removeItem(CONTINUE); return v; } catch { return false; }
}
function pendingLook(): Settings | null { try { const v = localStorage.getItem(PENDING_LOOK); return v ? JSON.parse(v) : null; } catch { return null; } }

/** The frame both parts share: glows, progress dots, the step sliding in, and the buttons. */
function TourFrame({ steps, step, setStep, children, foot, onSkip }: {
  steps: string[]; step: number; setStep: (n: number) => void; children: ReactNode; foot: ReactNode; onSkip?: () => void;
}) {
  const [dir, setDir] = useState(1);
  const go = (n: number) => { setDir(n > step ? 1 : -1); setStep(n); };
  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      if ((e.target as HTMLElement)?.closest?.("input, textarea")) return;
      if (e.key === "ArrowRight" && step < steps.length - 1) go(step + 1);
      if (e.key === "ArrowLeft" && step > 0) go(step - 1);
    };
    window.addEventListener("keydown", k);
    return () => window.removeEventListener("keydown", k);
  });   // eslint-disable-line react-hooks/exhaustive-deps
  return (
    <div className="tour" role="dialog" aria-modal="true" aria-label="Welcome to Jace Social">
      <div className="tour-glow a" aria-hidden /><div className="tour-glow b" aria-hidden /><div className="tour-glow c" aria-hidden />
      <div className="tour-top">
        <div className="tour-dots">{steps.map((s, i) => <button key={s} title={s} className={i === step ? "on" : i < step ? "done" : ""} onClick={() => go(i)} />)}</div>
        {onSkip && <button className="btn small tour-skip" onClick={onSkip}>Skip</button>}
      </div>
      <div className="tour-stage">
        <div key={step} className={`tour-slide ${dir > 0 ? "from-right" : "from-left"}`}>{children}</div>
      </div>
      <div className="tour-foot">
        {step > 0 && <button className="btn" onClick={() => go(step - 1)}>← Back</button>}
        {foot}
      </div>
    </div>
  );
}

// --- little animated pictures for each step ------------------------------------------------------------

export function ArtLogo() {
  return <div className="art art-logo"><svg viewBox="0 0 48 48" aria-hidden><path d="M16 12h16a6 6 0 0 1 6 6v8a6 6 0 0 1-6 6H22l-8.5 7 1.4-7.1A6 6 0 0 1 10 26v-8a6 6 0 0 1 6-6z" /></svg>
    {[0, 1, 2, 3, 4, 5].map((i) => <i key={i} style={{ ["--i" as string]: i }} />)}</div>;
}
function ArtChat() {
  return <div className="art art-chat">
    <span className="bubble l" style={{ ["--i" as string]: 0 }}>hey! want to play? ⛏️</span>
    <span className="bubble r" style={{ ["--i" as string]: 1 }}>yes!! join my world 🌍</span>
    <span className="bubble l" style={{ ["--i" as string]: 2 }}>on my way 🚀</span>
    <span className="typing" style={{ ["--i" as string]: 3 }}><b /><b /><b /></span>
  </div>;
}
function ArtServers() {
  return <div className="art art-servers">
    {["🏰", "🎨", "⚔️", "🎵", "🌱"].map((e, i) => <span key={e} className="srv" style={{ ["--i" as string]: i }}>{e}</span>)}
    <div className="wave">{[0, 1, 2, 3, 4, 5, 6].map((i) => <b key={i} style={{ ["--i" as string]: i }} />)}</div>
  </div>;
}
function ArtMinecraft() {
  return <div className="art art-mc">{Array.from({ length: 16 }, (_, i) => <i key={i} style={{ ["--i" as string]: i }} className={`b${(i * 7) % 4}`} />)}</div>;
}
export function ArtDone() {
  return <div className="art art-done">{Array.from({ length: 24 }, (_, i) => <i key={i} style={{ ["--i" as string]: i }} />)}<span>🎉</span></div>;
}

// --- part 1: before signing in --------------------------------------------------------------------------

export function TourBeforeSignIn({ account }: { account: ReactNode }) {
  const steps = ["Welcome", "Chat", "Servers", "Minecraft", "Your look", "Your account"];
  const [step, setStep] = useState(0);
  const [look, setLook] = useState<Settings>(() => pendingLook() ?? { theme: "dark" });
  const pick = (theme: NonNullable<Settings["theme"]>) => {
    const next: Settings = { theme, accent: null };
    setLook(next); applySettings(next);
    try { localStorage.setItem(PENDING_LOOK, JSON.stringify(next)); } catch { /* fine */ }
  };
  useEffect(() => { applySettings(look); }, []);   // eslint-disable-line react-hooks/exhaustive-deps
  const last = step === steps.length - 1;
  return (
    <TourFrame steps={steps} step={step} setStep={setStep} onSkip={last ? undefined : () => setStep(steps.length - 1)}
      foot={!last && <button className="btn primary tour-next" onClick={() => setStep(step + 1)}>{step === 0 ? "Get started →" : "Next →"}</button>}>
      {step === 0 && <div className="tour-hero"><ArtLogo /><h1>Welcome to <span className="grad">Jace Social</span></h1>
        <p>Friends, chats, servers and voice - with Minecraft built in.</p></div>}
      {step === 1 && <div className="tour-pane"><ArtChat /><div><h2>Chat with your friends</h2>
        <p>Messages, group chats, voice and video calls, screen sharing - on the web, your computer, your phone and inside Minecraft.</p></div></div>}
      {step === 2 && <div className="tour-pane"><ArtServers /><div><h2>Servers for every group</h2>
        <p>Channels, voice rooms, stages, forums, roles and bots. Find communities in 🧭 Discover, or make your own in a click.</p></div></div>}
      {step === 3 && <div className="tour-pane"><ArtMinecraft /><div><h2>Minecraft, built in</h2>
        <p>See what friends are playing, join their worlds with one click, chat from inside the game with the Jace Social mod, and host your world for friends.</p></div></div>}
      {step === 4 && <div className="tour-pane tour-look"><div><h2>Make it yours</h2>
        <p>Pick a look - the whole app changes as you click. There&apos;s a Theme Store and an editor for every pixel later on.</p></div>
        <div className="tour-themes">{THEME_NAMES.filter(([id]) => id !== "system").map(([id, label, bg]) => (
          <button key={id} className={`theme-card${look.theme === id ? " on" : ""}`} onClick={() => pick(id)}><span className="theme-swatch" style={{ background: bg }} />{label}</button>
        ))}</div></div>}
      {last && <div className="tour-account"><h2>Add your account</h2>
        <p>Sign in with Jace or your Minecraft account. New here? Signing in makes your Jace Social account.</p>
        <div className="tour-account-box" onClickCapture={startTourAfterSignIn}>{account}</div></div>}
    </TourFrame>
  );
}

// --- part 2: after signing in ----------------------------------------------------------------------------

export function TourAfterSignIn({ me, onDone, onSaved, onError, onOpenServer, onDiscover, onCreateServer }: {
  me: Me; onDone: () => void; onSaved: (m: Me) => void; onError: Err; onOpenServer: (id: string) => void; onDiscover: () => void; onCreateServer: () => void;
}) {
  const steps = ["You", "Friends", "Servers", "Discover", "Done"];
  const [step, setStep] = useState(0);
  const [name, setName] = useState(me.display_name ?? "");
  const [friend, setFriend] = useState("");
  const [sent, setSent] = useState<string[]>([]);
  const [joining, setJoining] = useState(false);
  const [joined, setJoined] = useState<string | null>(null);   // the official server, joined here: opened when the tour ends
  // what to open when the tour ends (the buttons in the steps pick it and the tour carries on)
  const [then, setThen] = useState<"discover" | "create" | null>(null);
  // the look picked before signing in becomes yours
  useEffect(() => {
    const look = pendingLook();
    if (!look) return;
    try { localStorage.removeItem(PENDING_LOOK); } catch { /* fine */ }
    void api<Me>("/me", { method: "PATCH", body: { settings: look } }).then(onSaved).catch(() => {});
  }, []);   // eslint-disable-line react-hooks/exhaustive-deps
  async function finish() {
    try { if (!me.onboarded) onSaved(await api<Me>("/me", { method: "PATCH", body: { onboarded: true } })); } catch { /* fine */ }
    if (then === "discover") onDiscover();
    else if (then === "create") onCreateServer();
    else if (joined) onOpenServer(joined);
    else onDone();
  }
  async function next() {
    if (step === 0 && name.trim() !== (me.display_name ?? "")) {
      try { onSaved(await api<Me>("/me", { method: "PATCH", body: { display_name: name.trim() } })); } catch (e) { onError((e as Error).message); return; }
    }
    if (step === steps.length - 1) return finish();
    setStep(step + 1);
  }
  async function joinOfficial() {
    setJoining(true);
    try {
      const r = await api<{ server: { id: string } }>("/invites/jacesocial", { body: {} });
      setJoined(r.server.id);                       // the tour carries on; the server opens at the end
      setStep(step + 1);
    } catch (e) { onError((e as Error).message); }
    setJoining(false);
  }
  return (
    <TourFrame steps={steps} step={step} setStep={setStep} onSkip={() => void finish()}
      foot={<button className="btn primary tour-next" onClick={() => void next()}>{step === steps.length - 1 ? "Let's go! 🚀" : "Next →"}</button>}>
      {step === 0 && <div className="tour-hero"><div className="tour-me"><Avatar p={me} size={110} />
        <label className="btn small">Change picture<input type="file" accept="image/png,image/jpeg,image/gif,image/webp" hidden onChange={async (e) => {
          const f = e.target.files?.[0];
          if (!f) return;
          try { await api("/me/avatar", { raw: f }); onSaved(await api<Me>("/me")); } catch (err) { onError((err as Error).message); }
        }} /></label></div>
        <h1>{me.onboarded ? "Welcome back" : "Welcome"}, <span className="grad">{me.display_name || me.name}</span>!</h1>
        <p>This is how friends see you.</p>
        <input className="tour-input" value={name} maxLength={32} placeholder={`Display name (${me.name})`} onChange={(e) => setName(e.target.value)} /></div>}
      {step === 1 && <div className="tour-pane"><ArtChat /><div><h2>Find your friends</h2>
        <p>Type <b>#</b> and a friend&apos;s Minecraft username, or <b>@</b> and their handle or Jace name. It works even if they haven&apos;t joined yet.</p>
        <AddFriendForm value={friend} onChange={setFriend} onSend={async (n) => {
          try { const r = await api<{ friend: { name: string } }>("/friends", { body: { name: n } }); setSent([...sent, r.friend.name]); setFriend(""); }
          catch (err) { onError((err as Error).message); }
        }} />
        {sent.map((s) => <div key={s} className="small tour-sent">✓ Request sent to {s}</div>)}</div></div>}
      {step === 2 && <div className="tour-pane"><ArtServers /><div><h2>Join the Jace Social server</h2>
        <p>The official server: news, help, ideas, showcases - and lots of people to meet.</p>
        <div className="tour-row">
          <button className="btn primary" disabled={joining || !!joined} onClick={() => void joinOfficial()}>{joined ? "✓ Joined" : joining ? "Joining…" : "Join Jace Social"}</button>
          <button className={`btn${then === "create" ? " primary" : ""}`} onClick={() => { setThen(then === "create" ? null : "create"); if (then !== "create") setStep(step + 1); }}>
            {then === "create" ? "✓ Making a server after the tour" : "Make my own server"}</button>
        </div></div></div>}
      {step === 3 && <div className="tour-pane"><ArtMinecraft /><div><h2>Explore and customise</h2>
        <p><b>🧭 Discover</b> (in the server list) finds servers, bots and apps like the Minecraft Chat Bridge. <b>Settings → Appearance</b> has the Theme Store and an editor for every colour, corner and layout.</p>
        <div className="tour-row"><button className={`btn${then === "discover" ? " primary" : ""}`} onClick={() => { setThen(then === "discover" ? null : "discover"); if (then !== "discover") setStep(step + 1); }}>
          {then === "discover" ? "✓ Opening Discover after the tour" : "Open Discover"}</button></div></div></div>}
      {step === 4 && <div className="tour-hero"><ArtDone /><h1>You&apos;re all set!</h1>
        <p>{then === "discover" ? "Next: 🧭 Discover - find servers, bots and apps." : then === "create" ? "Next: making your own server." : joined ? "Next: the Jace Social server - say hi 👋" : "Have fun - and say hi in the Jace Social server 👋"}</p></div>}
    </TourFrame>
  );
}
