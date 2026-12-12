#!/usr/bin/env python3
"""A fake Ollama for testing the generation pipeline without a GPU or model
(idea taken from OpenKatzeAI's tests/mock_ollama.py).

It answers /api/version, /api/tags and /api/chat (NDJSON streaming) and plays a model that:
  * returns an analysis JSON and a specification JSON for the to-do test prompt,
  * writes each screen by echoing the baseline it receives (the Dashboard screen gets a deliberate
    compile error `UndefinedThing()` so the build-fix loop is exercised),
  * fixes files by removing that error.
Every request is appended to $MOCK_LOG (default /tmp/las_mock_log.jsonl).

Usage: python3 mock_ollama.py PORT
"""
import json, os, re, sys, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

LOG = open(os.environ.get("MOCK_LOG", "/tmp/las_mock_log.jsonl"), "a")

ANALYSIS = {
    "purpose": "Manage personal tasks", "app_name": "Todo Test",
    "features": [{"name": "Tasks", "description": "add, edit, delete, complete and filter tasks"}],
    "screens": [{"name": "Dashboard", "purpose": "overview"}, {"name": "Tasks", "purpose": "list"}],
    "navigation": "bottom bar", "data": [{"entity": "Task", "fields": [{"name": "title", "type": "String"}]}],
    "interactions": [], "permissions": [], "dependencies": [], "external_integrations": [], "questions": [],
}

SPEC = {
    "name": "Todo Test", "package": "com.example.todotest", "description": "A simple to-do app",
    "overview": "Tasks with persistence", "theme_mode": "dark", "primary_color": "#6750A4", "secondary_color": "#625B71",
    "icon_glyph": "check",
    "features": [{"name": "Task management", "description": "add, edit, delete, complete, filter", "screens": ["Tasks", "TaskEdit"]},
                 {"name": "Dashboard", "description": "overview", "screens": ["Dashboard"]}],
    "entities": [{"name": "Task", "fields": [{"name": "title", "type": "String", "required": True},
                                             {"name": "done", "type": "Boolean"}, {"name": "due", "type": "Date"}]}],
    "screens": [{"id": "Dashboard", "title": "Dashboard", "kind": "dashboard", "in_bottom_nav": True, "icon": "Home"},
                {"id": "Tasks", "title": "Tasks", "kind": "list", "entity": "Task", "in_bottom_nav": True, "icon": "CheckCircle"},
                {"id": "TaskEdit", "title": "Edit task", "kind": "form", "entity": "Task"},
                {"id": "Settings", "title": "Settings", "kind": "settings", "in_bottom_nav": True, "icon": "Settings"}],
    "start_screen": "Dashboard", "permissions": [], "external_integrations": [],
}


def answer_for(messages):
    system = messages[0]["content"] if messages else ""
    user = messages[-1]["content"] if messages else ""
    if "product analyst" in system:
        return json.dumps(ANALYSIS)
    if "Android architect" in system:
        return json.dumps(SPEC)
    if "fixing compilation errors" in system:
        body = user.split("FULL FILE:\n", 1)[1].split("\nCONTRACT:", 1)[0]
        lines = [re.sub(r"^\s*\d+ \| ?", "", l) for l in body.splitlines()]
        code = "\n".join(l for l in lines if "UndefinedThing" not in l)
        return "Here is the fix:\n```kotlin\n" + code + "\n```"
    if "ONE screen file" in system:
        m = re.search(r"```kotlin\n(.*?)```", user, re.S)
        code = m.group(1) if m else ""
        if "Icons.Filled.Settings in the AppScreen actions" in user:
            code = code.replace("AppScreen(title = ", "AppScreen(actions = { IconButton(onClick = { nav.open(Routes.Settings) }) { Icon(Icons.Filled.Settings, contentDescription = \"Settings\") } }, title = ", 1)
        if "SCREEN TO WRITE: DashboardScreen" in user:
            code = code.replace("    AppScreen(", "    UndefinedThing()\n    AppScreen(", 1)
        return "```kotlin\n" + code + "```"
    if "inside an Android app generator" in system and "background" in user.split("USER REQUEST:")[-1].lower():
        return json.dumps({"summary": "Made the background dark blue and added a settings button at the top right of the dashboard.", "answer": "",
                           "spec": {"background_color": "#0B1E3F"},
                           "modify": [{"screen": "Dashboard", "instructions": "add an IconButton with Icons.Filled.Settings in the AppScreen actions that opens Routes.Settings"}]})
    if "inside an Android app generator" in system:
        return json.dumps({"summary": "Changed the primary color to blue and added a statistics screen.", "answer": "",
                           "spec": {"primary_color": "#1E66F5", "screens": SPEC["screens"] + [
                               {"id": "Statistics", "title": "Statistics", "kind": "stats", "in_bottom_nav": True, "icon": "DateRange"}]},
                           "modify": []})
    return "{}"


class H(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def _send(self, code, obj):
        d = json.dumps(obj).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(d)))
        self.end_headers()
        self.wfile.write(d)

    def do_GET(self):
        if self.path == "/api/version":
            return self._send(200, {"version": "0.99.0-mock"})
        if self.path == "/api/tags":
            return self._send(200, {"models": [{"name": "mock-coder:7b", "size": 4_700_000_000,
                                                "details": {"family": "mock", "parameter_size": "7B", "quantization_level": "Q4_K_M"}}]})
        self._send(404, {"error": "not found"})

    def do_POST(self):
        n = int(self.headers.get("Content-Length") or 0)
        body = json.loads(self.rfile.read(n) or b"{}")
        LOG.write(json.dumps({"path": self.path, "body": body}) + "\n")
        LOG.flush()
        if self.path != "/api/chat":
            return self._send(404, {"error": "not found"})
        text = answer_for(body.get("messages", []))
        self.send_response(200)
        self.send_header("Content-Type", "application/x-ndjson")
        self.end_headers()
        for i in range(0, len(text), 400):
            self.wfile.write((json.dumps({"message": {"role": "assistant", "content": text[i:i + 400]}, "done": False}) + "\n").encode())
            self.wfile.flush()
            time.sleep(0.001)
        self.wfile.write((json.dumps({"message": {"role": "assistant", "content": ""}, "done": True}) + "\n").encode())


if __name__ == "__main__":
    ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), H).serve_forever()
