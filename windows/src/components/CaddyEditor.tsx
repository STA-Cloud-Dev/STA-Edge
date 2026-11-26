import { useEffect, useRef } from "react";
import { basicSetup } from "codemirror";
import { EditorView } from "@codemirror/view";
import { Compartment, EditorState, Transaction } from "@codemirror/state";
import {
  StreamLanguage,
  syntaxHighlighting,
  HighlightStyle,
} from "@codemirror/language";
import { autocompletion, completeFromList } from "@codemirror/autocomplete";
import { tags } from "@lezer/highlight";
const directives = [
  "reverse_proxy",
  "tls",
  "encode",
  "log",
  "header",
  "redir",
  "handle",
  "handle_path",
  "route",
  "respond",
  "root",
  "file_server",
  "import",
  "basic_auth",
  "php_fastcgi",
  "try_files",
  "rewrite",
  "bind",
  "email",
  "admin",
  "auto_https",
  "transport",
  "health_uri",
  "lb_policy",
  "flush_interval",
];
const language = StreamLanguage.define({
  token(stream) {
    if (stream.eatSpace()) return null;
    if (stream.peek() === "#") {
      stream.skipToEnd();
      return "comment";
    }
    if (stream.match(/^"(?:[^"\\]|\\.)*"/)) return "string";
    if (stream.match(/^\{\$[^}]*\}/)) return "variableName";
    if (stream.match(/^[{}]/)) return "bracket";
    if (stream.match(/^@[\w-]+/)) return "variableName";
    const match = stream.match(/^[^\s{}#]+/);
    if (match && typeof match !== "boolean")
      return directives.includes(match[0])
        ? "keyword"
        : /^\d+$/.test(match[0])
          ? "number"
          : null;
    stream.next();
    return null;
  },
});
const highlights = HighlightStyle.define([
  { tag: tags.keyword, color: "var(--blue)" },
  { tag: tags.string, color: "var(--green)" },
  { tag: tags.comment, color: "var(--subtle)" },
  { tag: tags.variableName, color: "var(--cyan)" },
  { tag: tags.number, color: "var(--amber)" },
]);
export function CaddyEditor({
  value,
  onChange,
  disabled,
}: {
  value: string;
  onChange: (value: string) => void;
  disabled: boolean;
}) {
  const container = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  const callback = useRef(onChange);
  callback.current = onChange;
  const editable = useRef(new Compartment());
  useEffect(() => {
    if (!container.current) return;
    view.current = new EditorView({
      parent: container.current,
      state: EditorState.create({
        doc: value,
        extensions: [
          basicSetup,
          language,
          syntaxHighlighting(highlights),
          autocompletion({
            override: [
              completeFromList(
                directives.map((label) => ({ label, type: "keyword" })),
              ),
            ],
          }),
          editable.current.of(EditorView.editable.of(!disabled)),
          EditorView.updateListener.of((update) => {
            if (update.docChanged)
              callback.current(update.state.doc.toString());
          }),
          EditorView.contentAttributes.of({
            "aria-label": "Caddyfile editor",
            spellcheck: "false",
          }),
          EditorView.theme(
            {
              "&": {
                backgroundColor: "var(--input)",
                color: "var(--text)",
                height: "510px",
              },
              ".cm-content": {
                fontFamily: "Consolas, monospace",
                fontSize: "12px",
                lineHeight: "1.8",
                padding: "18px 0",
              },
              ".cm-scroller": { overflow: "auto" },
              ".cm-gutters": {
                backgroundColor: "var(--panel)",
                color: "var(--subtle)",
                borderColor: "var(--line)",
              },
              ".cm-activeLine": {
                backgroundColor:
                  "color-mix(in srgb,var(--blue) 5%,transparent)",
              },
              ".cm-activeLineGutter": { backgroundColor: "var(--panel-hover)" },
              ".cm-cursor": { borderLeftColor: "var(--text)" },
              ".cm-selectionBackground,&.cm-focused .cm-selectionBackground": {
                backgroundColor:
                  "color-mix(in srgb,var(--blue) 25%,transparent)",
              },
              ".cm-panels": {
                backgroundColor: "var(--panel)",
                color: "var(--text)",
              },
              ".cm-tooltip": {
                backgroundColor: "var(--panel-hover)",
                color: "var(--text)",
                borderColor: "var(--line)",
              },
            },
            { dark: document.documentElement.dataset.theme !== "light" },
          ),
        ],
      }),
    });
    return () => {
      view.current?.destroy();
      view.current = null;
    };
  }, []);
  useEffect(() => {
    const editor = view.current;
    if (editor && value !== editor.state.doc.toString())
      editor.dispatch({
        changes: { from: 0, to: editor.state.doc.length, insert: value },
        annotations: Transaction.addToHistory.of(false),
      });
  }, [value]);
  useEffect(() => {
    view.current?.dispatch({
      effects: editable.current.reconfigure(EditorView.editable.of(!disabled)),
    });
  }, [disabled]);
  return <div ref={container} className="caddy-code-editor" />;
}
