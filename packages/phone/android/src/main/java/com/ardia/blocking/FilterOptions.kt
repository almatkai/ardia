package com.ardia.blocking

internal object FilterOptions {
    val skipped = setOf(
        "csp", "removeparam", "queryprune", "redirect-rule", "rewrite", "replace", "header", "permissions", "urltransform", "uritransform",
        "method", "to", "denyallow", "sitekey", "genericblock", "specifichide", "shide", "cookie", "hls", "jsonprune",
        "network", "app", "stealth", "urlskip", "inline-script", "inline-font", "strict1p", "strict3p", "strict-first-party",
        "strict-third-party", "cname", "ipaddress", "popunder", "webrtc", "object-subrequest", "doc-elemhide", "content", "extension",
        "jsinject", "xmlprune",
    )
    private val handled = setOf(
        "third-party", "3p", "first-party", "1p", "match-case", "important", "all", "redirect", "empty", "mp4", "document", "doc",
        "elemhide", "ehide", "generichide", "ghide", "domain", "from", "badfilter",
    )

    fun isLeftIn(body: String): Boolean {
        var dollar = body.indexOf('$')
        while (dollar >= 0) {
            var start = dollar + 1
            if (body.getOrNull(start) == '~') start++
            var end = start
            while (end < body.length && (body[end].isLetterOrDigit() || body[end] == '-' || body[end] == '_')) end++
            val named = end > start && (end == body.length || body[end] == ',' || body[end] == '=')
            if (named && !isEscaped(body, dollar)) {
                val name = body.substring(start, end).lowercase()
                val afterRegex = dollar > 1 && body[dollar - 1] == '/' && !isEscaped(body, dollar - 1)
                if (afterRegex || name in handled || name in skipped || FilterParser.resourceType(name) != null) return true
            }
            dollar = body.indexOf('$', dollar + 1)
        }
        return false
    }

    private fun isEscaped(text: String, at: Int): Boolean {
        var slashes = 0
        while (at - slashes > 0 && text[at - slashes - 1] == '\\') slashes++
        return slashes % 2 == 1
    }
}
