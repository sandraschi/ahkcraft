; Claude Code chats as Markdown. Needs lib\JSON.ahk.
;
; Claude Code (terminal and the Code tab of Claude Desktop) writes one
; <session id>.jsonl per chat to ~/.claude/projects/<folder>/. Ordinary Claude
; Desktop chats are not on this PC, so they cannot be listed here.
;
; The files grow past 150 MB and single lines past 2 million characters.
; File.ReadLine stops at 65534 characters, so everything here reads in chunks.

ClaudeChatRoot() {
    base := EnvGet("CLAUDE_CONFIG_DIR")
    if (base = "")
        base := EnvGet("USERPROFILE") "\.claude"
    return base "\projects"
}

; The newest chats: array of Maps with path, id, time (YYYYMMDDHH24MISS), size, title, project.
ClaudeChatList(root, limit := 30) {
    found := ""
    ; One level only: files deeper down belong to subagents, not to chats.
    Loop Files root "\*", "D" {
        Loop Files A_LoopFileFullPath "\*.jsonl"
            found .= A_LoopFileTimeModified "|" A_LoopFileSize "|" A_LoopFileFullPath "`n"
    }
    chats := []
    Loop Parse Sort(RTrim(found, "`n"), "R"), "`n" {
        if (A_LoopField = "" || chats.Length >= limit)
            break
        part := StrSplit(A_LoopField, "|", , 3)
        SplitPath(part[3], , , , &id)
        chat := Map("path", part[3], "id", id, "time", part[1], "size", Integer(part[2]))
        ClaudeChatInfo(chat)
        chats.Push(chat)
    }
    return chats
}

; Fills in title and project. Both are written again on every turn, so the end of the file has them.
ClaudeChatInfo(chat) {
    chat["title"] := ""
    chat["project"] := ""
    for _, bytes in [0x80000, 0x800000] {
        ClaudeChatScan(chat, ClaudeChatPart(chat["path"], bytes, true))
        if ((chat["title"] != "" && chat["project"] != "") || bytes >= chat["size"])
            break
    }
    if (chat["title"] = "")
        ClaudeChatScan(chat, ClaudeChatPart(chat["path"], 0x80000, false))
    if (chat["title"] = "")
        chat["title"] := "(no title)"
}

ClaudeChatPart(path, bytes, fromEnd) {
    try {
        f := FileOpen(path, "r", "UTF-8")
        if (fromEnd && f.Length > bytes)
            f.Seek(-bytes, 2)
        text := f.Read(bytes)
        f.Close()
        return text
    }
    return ""
}

ClaudeChatScan(chat, text) {
    ; A quoted copy of such a line inside a message has \" and so never matches.
    for _, kind in ["custom", "ai"] {
        if (chat["title"] != "")
            break
        at := InStr(text, '{"type":"' kind '-title"', true, -1)
        if (at) {
            line := SubStr(text, at, (InStr(text, "`n", , at) || StrLen(text) + 1) - at)
            try chat["title"] := Trim(RegExReplace(JSON.parse(line)[kind "Title"], "\s+", " "))
        }
    }
    if (chat["project"] = "") {
        at := InStr(text, '"cwd":"', true, -1)
        if (at && RegExMatch(text, '"cwd":"((?:[^"\\]|\\.)+)"', &m, at)) {
            cwd := StrReplace(m[1], "\\", "\")
            SplitPath(cwd, &folder)
            chat["project"] := InStr(cwd, "\scratch-workspaces\") ? "(no folder)" : (folder = "" ? cwd : folder)
        }
    }
}

; Writes the chat to outPath. Returns the number of messages; 0 means nothing was written.
ClaudeChatExport(chat, outPath) {
    md := "", speaker := "", count := 0, seen := Map()
    f := FileOpen(chat["path"], "r", "UTF-8")
    rest := ""
    while (!f.AtEOF) {
        buf := rest . f.Read(0x400000)
        pos := 1
        while (nl := InStr(buf, "`n", , pos)) {
            ; Messages start with parentUuid. The rest is bookkeeping, and most of the file.
            if (SubStr(buf, pos, 14) == '{"parentUuid":')
                ClaudeChatLine(SubStr(buf, pos, nl - pos), &md, &speaker, &count, seen)
            pos := nl + 1
        }
        rest := SubStr(buf, pos)
    }
    f.Close()
    if (SubStr(rest, 1, 14) == '{"parentUuid":')
        ClaudeChatLine(rest, &md, &speaker, &count, seen)
    if (!count)
        return 0
    head := "# " chat["title"] "`n`n"
    head .= "- Project: " chat["project"] "`n"
    head .= "- Last change: " FormatTime(chat["time"], "yyyy-MM-dd HH:mm") "`n"
    head .= "- Session: " chat["id"] "`n"
    head .= "- Messages only. Tool calls, their output and thinking are left out.`n"
    out := FileOpen(outPath, "w", "UTF-8-RAW")
    out.Write(head . md)
    out.Close()
    return count
}

ClaudeChatLine(line, &md, &speaker, &count, seen) {
    ; Cheap tests first: tool results are most of the bytes and need no parsing.
    if (InStr(line, '"type":"tool_result"', true))
        return
    if (!InStr(line, '"type":"user"', true) && !InStr(line, '"type":"queued_command"', true)
        && !(InStr(line, '"type":"assistant"', true) && InStr(line, '"type":"text"', true)))
        return
    try rec := JSON.parse(line)
    catch
        return ; the last line can be half written while the chat is running
    kind := rec.Get("type", "")
    if (rec.Get("isSidechain", false) || rec.Get("isMeta", false) || rec.Get("isCompactSummary", false))
        return
    if (kind = "assistant") {
        who := "Claude", content := rec["message"]["content"], origin := ""
    } else if (kind = "user") {
        who := "You", content := rec["message"]["content"], origin := rec.Get("origin", "")
    } else if (kind = "attachment" && rec["attachment"].Get("type", "") = "queued_command") {
        ; Typed while Claude was working.
        if (rec["attachment"].Get("commandMode", "") != "prompt")
            return
        who := "You", content := rec["attachment"].Get("prompt", ""), origin := rec["attachment"].Get("origin", "")
    } else {
        return
    }
    ; Task notices and messages of other sessions also arrive as "user".
    if (origin is Map && origin.Get("kind", "human") != "human")
        return
    text := ClaudeChatText(content, who = "You")
    if (text = "")
        return
    uuid := rec.Get("uuid", "")
    if (uuid != "") {
        if (seen.Has(uuid))
            return
        seen[uuid] := true
    }
    if (who != speaker || who = "You")
        md .= "`n## " who ClaudeChatTime(rec.Get("timestamp", "")) "`n"
    md .= "`n" text "`n"
    speaker := who
    count++
}

ClaudeChatText(content, fromUser) {
    if !(content is Array)
        return ClaudeChatClean(content, fromUser)
    text := ""
    for _, block in content {
        kind := block.Get("type", "")
        if (kind = "text")
            piece := ClaudeChatClean(block.Get("text", ""), fromUser)
        else if (fromUser && (kind = "image" || kind = "document"))
            piece := "[" kind "]"
        else
            continue
        if (piece != "")
            text .= (text = "" ? "" : "`n`n") piece
    }
    return text
}

; Drops what the program, not the person, put into a message.
ClaudeChatClean(text, fromUser) {
    text := StrReplace(text, "`r`n", "`n")
    if (fromUser) {
        while (from := InStr(text, "<system-reminder>", true)) {
            to := InStr(text, "</system-reminder>", true, from)
            if (!to)
                break
            text := SubStr(text, 1, from - 1) . SubStr(text, to + 18)
        }
        text := Trim(text, " `t`r`n")
        if (RegExMatch(text, "^<(task-notification|local-command-)"))
            return ""
        if (RegExMatch(text, "s)^<command-(?:name|message)>.*?<command-name>|^<command-name>")) {
            RegExMatch(text, "s)<command-name>(.*?)</command-name>", &name)
            RegExMatch(text, "s)<command-args>(.*?)</command-args>", &args)
            return Trim((name ? name[1] : "") " " (args ? args[1] : ""))
        }
    }
    return Trim(text, " `t`r`n")
}

; " - 2026-12-31 23:05" in local time, from "2026-12-31T22:05:44.807Z".
ClaudeChatTime(iso) {
    if (!RegExMatch(iso, "^(\d{4})-(\d\d)-(\d\d)T(\d\d):(\d\d):(\d\d)", &t))
        return ""
    ; Windows applies the clock change that was valid on that date, not today's.
    utc := Buffer(16, 0), loc := Buffer(16, 0)
    for i, value in [t[1], t[2], 0, t[3], t[4], t[5], t[6], 0]
        NumPut("UShort", Integer(value), utc, (i - 1) * 2)
    if (!DllCall("SystemTimeToTzSpecificLocalTime", "Ptr", 0, "Ptr", utc, "Ptr", loc))
        return ""
    part := (i) => NumGet(loc, i * 2, "UShort")
    return Format(" - {:04}-{:02}-{:02} {:02}:{:02}", part(0), part(1), part(3), part(4), part(5))
}

; claude-<title>-<first 8 of the id>.md
ClaudeChatFileName(chat) {
    slug := Trim(RegExReplace(StrLower(chat["title"]), "[^a-z0-9]+", "-"), "-")
    slug := RTrim(SubStr(slug, 1, 60), "-")
    return "claude-" (slug = "" ? "chat" : slug) "-" SubStr(chat["id"], 1, 8) ".md"
}
