// social.jace.company/server-file: how to make a server file (lib/serverFile.ts) - what goes in it,
// every permission name, and a full example (public/example-server.json) to download and change.
import type { Metadata } from "next";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { P, PERMISSION_INFO } from "@/lib/permbits";
import "@/app/home.css";

export const metadata: Metadata = { title: "Server files · Jace Social", description: "How to make a Jace Social server file: roles, channels, rules and onboarding in one file." };

const NAME_OF = Object.fromEntries(Object.entries(P).map(([k, v]) => [v, k])) as Record<number, string>;

function Field({ name, children, need }: { name: string; children: React.ReactNode; need?: boolean }) {
  return <tr><td><code>{name}</code>{need && <span className="sf-need"> needed</span>}</td><td>{children}</td></tr>;
}

export default function ServerFileDocs() {
  const example = readFileSync(join(process.cwd(), "public", "example-server.json"), "utf8");
  return (
    <div className="site legal-hub server-file-docs">
      <main className="wrap">
        <p><a href="/">← Jace Social</a></p>
        <h1>📄 Server files</h1>
        <p className="muted">
          A server file holds a whole server&apos;s setup: its roles, channels, rules, welcome screen and onboarding questions.
          Import one to make a ready-made server in a click. Members, messages, bans and invites are never in a server file.
        </p>
        <nav className="legal-nav">
          <a href="#use">Using one</a><a href="#write">Writing one</a><a href="#permissions">Permissions</a><a href="#example">Example</a>
        </nav>

        <section id="use" className="legal-section">
          <h2>Using server files</h2>
          <ul>
            <li><b>Export:</b> open a server you manage → Server settings → <b>📄 Export server file</b>. You get a <code>.jaceserver.json</code> file.</li>
            <li><b>Import:</b> click <b>＋</b> in the server list → <b>Import from a server file</b> → choose the file. A new server is made with everything in it, and you own it.</li>
            <li>Share files with friends so they can start their own server from yours, or keep one as a backup of your setup.</li>
            <li>Names, topics, rules and questions in the file go through Jace&apos;s auto moderation, like everything else.</li>
          </ul>
          <p><a className="btn primary" href="/example-server.json" download="example.jaceserver.json">⬇ Download the example file</a></p>
        </section>

        <section id="write" className="legal-section">
          <h2>Writing one yourself</h2>
          <p className="muted">
            A server file is <a href="https://www.json.org" target="_blank" rel="noopener">JSON</a> - plain text you can write in any editor
            (Notepad, VS Code…). The easiest start is the example below: download it, change the names, import it.
            Things point to each other by name: a channel&apos;s permissions name the roles, onboarding answers name the roles they give.
          </p>
          <h3>The top</h3>
          <table className="sf-table"><tbody>
            <Field name="format" need><code>&quot;jace-social-server&quot;</code> - exactly this.</Field>
            <Field name="version" need><code>1</code></Field>
            <Field name="server" need>The server itself - below.</Field>
            <Field name="everyone">What everyone can do: <code>{`{ "permissions": [...] }`}</code>. Left out: the usual (see, send, react, voice…).</Field>
            <Field name="roles">A list of roles, most important first.</Field>
            <Field name="channels">A list of categories (each with its channels) and channels.</Field>
            <Field name="welcome">The welcome screen new members see.</Field>
            <Field name="onboarding">Questions new members answer to get roles.</Field>
          </tbody></table>

          <h3><code>server</code></h3>
          <table className="sf-table"><tbody>
            <Field name="name" need>Up to 48 characters.</Field>
            <Field name="description">Up to 300 characters.</Field>
            <Field name="accent_color">A colour like <code>&quot;#3ddc84&quot;</code>.</Field>
            <Field name="rules">Up to 2000 characters. <code>\n</code> starts a new line. New members agree to these.</Field>
            <Field name="icon_url, banner_url">Only kept when they&apos;re pictures already on Jace Social (from an export). Add your own after importing.</Field>
          </tbody></table>

          <h3><code>roles</code> - each one</h3>
          <table className="sf-table"><tbody>
            <Field name="name" need>Up to 32 characters, different from the other roles. (Don&apos;t list <code>@everyone</code> here - use <code>everyone</code>.)</Field>
            <Field name="color">Like <code>&quot;#4f8fd6&quot;</code>.</Field>
            <Field name="icon">An emoji shown next to names.</Field>
            <Field name="hoist"><code>true</code>: shown in its own group in the member list.</Field>
            <Field name="mentionable"><code>true</code>: anyone can @mention it.</Field>
            <Field name="permissions">A list of <a href="#permissions">permission names</a>, like <code>[&quot;KICK&quot;, &quot;TIMEOUT&quot;]</code>.</Field>
          </tbody></table>

          <h3><code>channels</code></h3>
          <p className="muted">Each item is a category <code>{`{ "name": "Chat", "kind": "category", "channels": [ ... ] }`}</code> or a channel on its own.</p>
          <table className="sf-table"><tbody>
            <Field name="name" need>Up to 48 characters. Text channels become lowercase-with-dashes.</Field>
            <Field name="kind"><code>text</code> (if left out), <code>voice</code>, <code>announcement</code>, <code>forum</code>, <code>media</code> or <code>stage</code> - or <code>category</code> at the top level.</Field>
            <Field name="topic">Up to 200 characters, shown at the top.</Field>
            <Field name="slowmode">Seconds people wait between messages (up to 21600).</Field>
            <Field name="user_limit">Voice: how many can join (0 = no limit, up to 99).</Field>
            <Field name="tags">Forums and media: tags posts can have, like <code>{`[{ "name": "Question", "emoji": "❓" }]`}</code> (up to 20).</Field>
            <Field name="permissions">
              What roles can and can&apos;t do in this channel (or every channel in a category):{" "}
              <code>{`{ "@everyone": { "deny": ["SEND"] }, "Moderator": { "allow": ["SEND"] } }`}</code>
            </Field>
          </tbody></table>

          <h3><code>welcome</code></h3>
          <table className="sf-table"><tbody>
            <Field name="message">Up to 500 characters.</Field>
            <Field name="channels">Up to 5 channels to start in: <code>{`[{ "channel": "general", "emoji": "👋", "description": "Say hi" }]`}</code></Field>
          </tbody></table>

          <h3><code>onboarding</code> - each question</h3>
          <table className="sf-table"><tbody>
            <Field name="question" need>Up to 100 characters.</Field>
            <Field name="multiple"><code>true</code>: people can pick more than one answer.</Field>
            <Field name="options" need>Answers: <code>{`[{ "label": "Farms", "emoji": "🌾", "roles": ["Builder"] }]`}</code> - picking one gives those roles.</Field>
          </tbody></table>
          <p className="muted small">Limits: 200 KB, 50 roles, 200 channels, 10 questions with 20 answers each.</p>
        </section>

        <section id="permissions" className="legal-section">
          <h2>Permission names</h2>
          <p className="muted">Use these names (in capitals) in <code>permissions</code>, <code>allow</code> and <code>deny</code>. <code>ADMIN</code> means everything.</p>
          {PERMISSION_INFO.map((g) => (
            <div key={g.group}>
              <h3>{g.group}</h3>
              <table className="sf-table"><tbody>
                {g.items.map(([bit, label, desc, perChannel]) => (
                  <tr key={bit}><td><code>{NAME_OF[bit]}</code></td><td><b>{label}</b>{desc && <> - {desc}</>}{perChannel && <span className="muted small"> · can be set per channel</span>}</td></tr>
                ))}
              </tbody></table>
            </div>
          ))}
        </section>

        <section id="example" className="legal-section">
          <h2>A full example</h2>
          <p className="muted">A club with Admin, Moderator and Builder roles, read-only announcements, a help forum, a showcase, voice and a stage, a welcome screen and one onboarding question.</p>
          <p><a className="btn" href="/example-server.json" download="example.jaceserver.json">⬇ Download it</a></p>
          <pre className="sf-code">{example}</pre>
        </section>
        <p><a href="/">Jace Social</a></p>
      </main>
    </div>
  );
}
