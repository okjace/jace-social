import "./globals.css";
import { TermsNotice } from "@/components/Legal";
import { MOVE_SCRIPT } from "@/lib/moveHost";

export const metadata = {
  title: "Jace Social", description: "Friends, chat and servers - with Minecraft built in",
  appleWebApp: { capable: true, title: "Jace Social", statusBarStyle: "black-translucent" as const },
};
export const viewport = { themeColor: "#111317", width: "device-width", initialScale: 1, viewportFit: "cover" as const };

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en">
      {/* first thing on every page: the move from jace-social.vercel.app keeps you signed in (lib/moveHost.ts) */}
      <head><script dangerouslySetInnerHTML={{ __html: MOVE_SCRIPT }} /></head>
      <body>{children}<TermsNotice /></body>
    </html>
  );
}
