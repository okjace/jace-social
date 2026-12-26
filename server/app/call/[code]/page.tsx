// social.jace.company/call/<code>: a call link - join a video call, with your account or as a guest.
import type { Metadata } from "next";
import CallLink from "@/components/CallLink";

export const metadata: Metadata = { title: "Join the call · Jace Social", description: "You've been invited to a video call on Jace Social." };

export default async function Page({ params }: { params: Promise<{ code: string }> }) {
  return <CallLink code={(await params).code.toLowerCase()} />;
}
