#!/bin/sh
for last in "$@"; do :; done
echo '```json'
case "$last" in
  *"AI Maker target: boost"*)
    printf '%s\n' '{"name":"Mock Boost","summary":"Makes headings **red**. Made by the AI Maker mock.","files":[{"path":"boost.css","content":"h1, h2 { color: red !important; }\n"},{"path":"boost.js","content":"document.documentElement.dataset.aiMakerMock = \"1\";\n"}]}'
    ;;
  *"AI Maker target: plugin"*)
    printf '%s\n' '{"name":"Mock Plugin","summary":"Shows the active tab title in a right dock. Made by the AI Maker mock.","files":[{"path":"plugin.json","content":"{\n  \"manifest\": 3,\n  \"id\": \"mock-tab-title\",\n  \"name\": \"Mock Tab Title\",\n  \"version\": \"1.0.0\",\n  \"capabilities\": { \"tabs\": true, \"chrome\": true },\n  \"contributes\": { \"docks\": [{ \"id\": \"mock-tab-title.panel\", \"title\": \"Tab Title\", \"edge\": \"right\", \"view\": \"src/panel.tsx\" }] }\n}\n"},{"path":"src/panel.tsx","content":"import { active } from \"ardia/tabs\";\n\nexport default function Panel() {\n  return <div class=\"p-3 text-sm\">{active()?.title ?? \"No tab\"}</div>;\n}\n"},{"path":"README.md","content":"# Mock Tab Title\n\nShows the active tab title. Asks for tabs and chrome.\n"}]}'
    ;;
  *)
    printf '%s\n' '{"name":"Mock Copy Title","summary":"A toolbar button that copies the page title. Made by the AI Maker mock.","files":[{"path":"manifest.json","content":"{\n  \"manifest_version\": 3,\n  \"name\": \"Mock Copy Title\",\n  \"version\": \"1.0.0\",\n  \"description\": \"Copies the page title.\",\n  \"permissions\": [\"activeTab\", \"scripting\"],\n  \"action\": { \"default_title\": \"Copy title\" },\n  \"background\": { \"service_worker\": \"background.js\" }\n}\n"},{"path":"background.js","content":"chrome.action.onClicked.addListener((tab) => {\n  chrome.scripting.executeScript({ target: { tabId: tab.id }, func: () => navigator.clipboard.writeText(document.title) });\n});\n"}]}'
    ;;
esac
echo '```'
