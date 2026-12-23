"use client";
// A server's onboarding when you join it. (The welcome tour for Jace Social itself: Tour.tsx.)
import { useEffect, useState } from "react";
import { api, type ServerDetail } from "@/lib/client";
import { Markdown } from "./Markdown";
import { Avatar } from "./ui";
import { ArtDone, ArtLogo } from "./Tour";

type Err = (m: string) => void;

/** A server's onboarding: rules, questions that give roles, then the welcome screen. */
export function ServerOnboarding({ detail, onDone, onOpenChannel, onError, myRoles = [] }: {
  detail: ServerDetail; onDone: () => void; onOpenChannel: (id: string) => void; onError: Err;
  myRoles?: string[];   // doing it again: the answers whose roles you have start picked
}) {
  const s = detail.server;
  const questions = s.onboarding ?? [];
  const [agreed, setAgreed] = useState(false);
  const [answers, setAnswers] = useState<number[][]>(questions.map((q) => q.options.map((o, k) => ((o.role_ids ?? []).length && (o.role_ids ?? []).every((r) => myRoles.includes(r)) ? k : -1)).filter((k) => k >= 0)));
  const [step, setStep] = useState<"rules" | "questions" | "welcome">(s.rules ? "rules" : questions.length ? "questions" : "welcome");
  async function submit() {
    try {
      await api(`/servers/${s.id}/onboarding`, { body: { answers, agreed: agreed || !s.rules } });
      setStep("welcome");
    } catch (e) { onError((e as Error).message); }
  }
  const welcomeChannels = (s.welcome?.channels ?? []).map((w) => ({ ...w, channel: detail.channels.find((c) => c.id === w.id) })).filter((w) => w.channel);
  const canClose = step === "welcome" || detail.onboarded;
  useEffect(() => {
    const k = (e: KeyboardEvent) => { if (e.key === "Escape" && canClose) onDone(); };
    window.addEventListener("keydown", k);
    return () => window.removeEventListener("keydown", k);
  }, [canClose, onDone]);
  const steps = [...(s.rules ? ["rules" as const] : []), ...(questions.length ? ["questions" as const] : []), "welcome" as const];
  const label = { rules: "Rules", questions: "About you", welcome: "Welcome" };
  // the whole screen: the server's banner (or its colour) on top, the step in the middle, buttons at the bottom
  // the official Jace Social server: the tour's glows, the floating logo and confetti
  const official = !!(s as { official?: boolean }).official;
  return (
    <div className={`onboard-full${official ? " official" : ""}`} role="dialog" aria-modal="true" aria-label={`Welcome to ${s.name}`}>
      {official && <><div className="tour-glow a" aria-hidden /><div className="tour-glow b" aria-hidden /><div className="tour-glow c" aria-hidden /></>}
      <header className="onboard-hero" style={{
        background: s.banner_url ? `linear-gradient(180deg, rgba(0,0,0,.15), var(--bg) 96%), center / cover url(${s.banner_url})`
          : `linear-gradient(180deg, ${s.accent_color ?? "#1f2a24"}, var(--bg) 96%)`,
      }}>
        {canClose && <button className="icon-btn onboard-close" aria-label="Close" onClick={onDone}>✕</button>}
        {official ? <ArtLogo /> : <span className="onboard-icon"><Avatar p={{ name: s.name, avatar_url: s.icon_url }} size={88} /></span>}
        <h1>Welcome to {official ? <span className="grad">{s.name}</span> : s.name}</h1>
        {s.description && <p className="muted">{s.description}</p>}
        {steps.length > 1 && (
          <ol className="onboard-steps">
            {steps.map((x, i) => <li key={x} className={x === step ? "on" : steps.indexOf(step) > i ? "done" : ""}>{label[x]}</li>)}
          </ol>
        )}
      </header>
      <main className="onboard-body onboarding">
        <div key={step} className="onboard-step">
        {step === "rules" && <>
          <h2>Server rules</h2>
          <div className="card rules"><Markdown text={s.rules ?? ""} mentions={{ people: {}, roles: detail.roles }} /></div>
          <label className="check"><input type="checkbox" checked={agreed} onChange={(e) => setAgreed(e.target.checked)} /> I&apos;ve read and agree to the rules</label>
        </>}
        {step === "questions" && questions.map((q, i) => (
          <div key={i} className="onboard-question">
            <h2>{q.question}</h2>{q.multiple && <span className="muted small">Pick any that fit</span>}
            <div className="answer-grid">
              {q.options.map((o, k) => {
                const on = answers[i]?.includes(k);
                return <button key={k} className={`answer${on ? " on" : ""}`} style={{ ["--i" as string]: k }} onClick={() => setAnswers(answers.map((a, j) => j !== i ? a : q.multiple ? (on ? a.filter((x) => x !== k) : [...a, k]) : [k]))}>
                  {o.emoji && <span>{o.emoji}</span>} {o.label}</button>;
              })}
            </div>
          </div>
        ))}
        {step === "welcome" && <>
          {s.welcome?.message && <p className="onboard-message">{s.welcome.message}</p>}
          {welcomeChannels.length > 0 && <h2>Start here</h2>}
          {official && <ArtDone />}
          {welcomeChannels.map((w, k) => (
            <button key={w.id} className="welcome-channel" style={{ ["--i" as string]: k }} onClick={() => { onOpenChannel(w.id); onDone(); }}>
              <span className="welcome-emoji">{w.emoji || "#"}</span>
              <span className="grow"><b>#{w.channel!.name}</b>{w.description && <span className="muted small">{w.description}</span>}</span>
              <span>›</span>
            </button>
          ))}
        </>}
        </div>
      </main>
      <footer className="onboard-foot">
        {step === "rules" && <button className="btn primary" disabled={!agreed} onClick={() => (questions.length ? setStep("questions") : void submit())}>Continue</button>}
        {step === "questions" && <button className="btn primary" onClick={submit}>Finish</button>}
        {step === "welcome" && <button className="btn primary" onClick={onDone}>Let&apos;s go</button>}
      </footer>
    </div>
  );
}
