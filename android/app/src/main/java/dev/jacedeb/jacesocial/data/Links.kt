package dev.jacedeb.jacesocial.data

/** Links the app opens itself: invite links and routes from notifications. */
object Links {
    private val HOSTS = setOf("social.jace.company", "www.social.jace.company", "jace-social.vercel.app")
    /** The website's own pages at social.jace.company/<name>: not invite codes. */
    private val PAGES = setOf("app", "api", "invite", "legal", "privacy", "terms", "u", "altstore", "bot-blocks", "server-file",
        "icon.png", "apple-icon.png", "manifest.webmanifest", "favicon.ico", "robots.txt", "sitemap.xml", "download", "_next")
    private val CODE = Regex("^[A-Za-z0-9_-]{3,32}$")

    /** The invite code in an invite link, or null: jacesocial://invite/<code>,
     *  https://social.jace.company/invite/<code> and https://social.jace.company/<code> (the website's
     *  invite page, also custom links like /jacecraft). */
    fun inviteCode(link: String): String? {
        val l = link.trim()
        Regex("""^jacesocial://invite/([A-Za-z0-9_-]+)""").find(l)?.let { return it.groupValues[1] }
        val m = Regex("""^https?://([^/?#]+)(/[^?#]*)?""", RegexOption.IGNORE_CASE).find(l) ?: return null
        if (m.groupValues[1].lowercase() !in HOSTS) return null
        val parts = m.groupValues[2].trim('/').split('/').filter { it.isNotEmpty() }
        return when {
            parts.size == 2 && parts[0] == "invite" && CODE.matches(parts[1]) -> parts[1]
            parts.size == 1 && parts[0].lowercase() !in PAGES && CODE.matches(parts[0]) -> parts[0]
            else -> null
        }
    }

    /** Where a link opens in the app: a notification's route as it is, an invite as join/<code>. */
    fun route(link: String): String? {
        if (link.startsWith("chat/") || link.startsWith("server/")) return link
        return inviteCode(link)?.let { "join/$it" }
    }
}
