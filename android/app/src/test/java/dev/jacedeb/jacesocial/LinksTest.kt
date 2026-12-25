package dev.jacedeb.jacesocial

import dev.jacedeb.jacesocial.data.Links
import dev.jacedeb.jacesocial.data.ServerItem
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class LinksTest {
    @Test fun inviteLinks() {
        assertEquals("abc123", Links.inviteCode("jacesocial://invite/abc123"))
        assertEquals("abc123", Links.inviteCode("https://social.jace.company/invite/abc123"))
        assertEquals("abc123", Links.inviteCode("https://social.jace.company/abc123"))
        assertEquals("jacecraft", Links.inviteCode("https://social.jace.company/jacecraft/?ref=x"))
        assertEquals("abc123", Links.inviteCode("https://jace-social.vercel.app/invite/abc123"))
        assertEquals("Ab-c_9", Links.inviteCode("  https://www.social.jace.company/Ab-c_9#top "))
    }

    @Test fun notInviteLinks() {
        assertNull(Links.inviteCode("https://social.jace.company/terms"))
        assertNull(Links.inviteCode("https://social.jace.company/app"))
        assertNull(Links.inviteCode("https://social.jace.company/"))
        assertNull(Links.inviteCode("https://social.jace.company/u/steve"))
        assertNull(Links.inviteCode("https://example.com/abc123"))
        assertNull(Links.inviteCode("https://social.jace.company.evil.com/abc123"))
        assertNull(Links.inviteCode("https://social.jace.company/ab"))
    }

    @Test fun routes() {
        assertEquals("join/abc123", Links.route("jacesocial://invite/abc123"))
        assertEquals("chat/dm/x?title=Steve", Links.route("chat/dm/x?title=Steve"))
        assertEquals("server/x?title=", Links.route("server/x?title="))
        assertNull(Links.route("https://example.com"))
    }

    @Test fun serverBadgeSkipsMutedChannels() {
        val s = ServerItem("s", unread = 7, channels = mapOf("a" to 2, "b" to 5, "c" to null))
        assertEquals(7, s.unreadSkipping(emptyList()))
        assertEquals(2, s.unreadSkipping(listOf("b")))
        assertEquals(0, s.unreadSkipping(listOf("s")))            // the whole server muted
        assertEquals(4, ServerItem("old", unread = 4).unreadSkipping(listOf("a")))   // no per-channel counts: the total
    }
}
