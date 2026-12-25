<script lang="ts">
  import { indentWithTab } from "@codemirror/commands";
  import { rust } from "@codemirror/lang-rust";
  import { HighlightStyle, indentUnit, syntaxHighlighting } from "@codemirror/language";
  import { lintGutter, setDiagnostics } from "@codemirror/lint";
  import { Compartment, EditorState } from "@codemirror/state";
  import { EditorView, keymap } from "@codemirror/view";
  import { tags } from "@lezer/highlight";
  import { basicSetup } from "codemirror";
  import { untrack } from "svelte";
  import type { Fault } from "../lib/types";

  let { code, label, readonly = false, fault = null, onchange }: { code: string; label: string; readonly?: boolean; fault?: Fault | null; onchange?: (code: string) => void } = $props();
  let place: HTMLElement;
  let view = $state.raw<EditorView | null>(null);

  const colours = HighlightStyle.define([
    { tag: [tags.keyword, tags.controlKeyword, tags.definitionKeyword, tags.self], color: "var(--claude)" },
    { tag: [tags.number, tags.bool], color: "var(--warn)" },
    { tag: tags.string, color: "var(--buy)" },
    { tag: tags.comment, color: "var(--muted)" },
    { tag: [tags.function(tags.variableName), tags.function(tags.definition(tags.variableName))], color: "var(--brand)" },
  ]);
  // The colours are the app's own, so they change with its theme.
  const look = EditorView.theme({
    "&": { maxHeight: "60vh", backgroundColor: "var(--bg)", color: "var(--ink)", fontSize: "12.5px" },
    "&.cm-focused": { outline: "none" },
    ".cm-scroller": { overflow: "auto", fontFamily: '"IBM Plex Mono", ui-monospace, monospace', lineHeight: "19px" },
    ".cm-content": { caretColor: "var(--ink)" },
    ".cm-cursor": { borderLeftColor: "var(--ink)" },
    ".cm-gutters": { backgroundColor: "var(--surface)", color: "var(--muted)", borderRight: "1px solid var(--line)" },
    ".cm-activeLine, .cm-activeLineGutter": { backgroundColor: "color-mix(in srgb, var(--raised) 55%, transparent)" },
    "&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground, .cm-selectionBackground": { backgroundColor: "color-mix(in srgb, var(--brand) 28%, transparent)" },
    ".cm-selectionMatch, &.cm-focused .cm-matchingBracket": { backgroundColor: "color-mix(in srgb, var(--brand) 18%, transparent)" },
    ".cm-panels, .cm-tooltip": { backgroundColor: "var(--surface)", color: "var(--ink)", borderColor: "var(--line)" },
    ".cm-foldPlaceholder": { backgroundColor: "var(--raised)", borderColor: "var(--line)", color: "var(--muted)" },
  });
  const locked = new Compartment();
  const lock = (on: boolean) => locked.reconfigure([EditorState.readOnly.of(on), EditorView.contentAttributes.of({ "aria-label": label, "aria-readonly": String(on) })]);

  $effect(() => {
    const made = untrack(
      () =>
        new EditorView({
          parent: place,
          doc: code,
          extensions: [
            basicSetup,
            rust(),
            syntaxHighlighting(colours),
            look,
            lintGutter(),
            indentUnit.of("    "),
            // Escape and then Tab leaves the editor.
            keymap.of([indentWithTab]),
            locked.of([]),
            EditorView.updateListener.of((update) => {
              if (update.docChanged && update.transactions.some((t) => !t.annotation(fromOutside))) onchange?.(update.state.doc.toString());
            }),
          ],
        }),
    );
    view = made;
    return () => made.destroy();
  });

  $effect(() => view?.dispatch({ effects: lock(readonly) }));

  // Changed by something else than typing, such as Claude.
  $effect(() => {
    if (view && code !== view.state.doc.toString()) view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: code }, annotations: fromOutside.of(true) });
  });

  $effect(() => {
    if (!view) return;
    const { doc } = view.state;
    const line = fault && fault.line > 0 ? doc.line(Math.min(fault.line, doc.lines)) : null;
    // The whole line, without its indent.
    const marks = line && fault ? [{ from: line.from + (line.text.length - line.text.trimStart().length), to: line.to, severity: "error" as const, message: fault.message }] : [];
    view.dispatch(setDiagnostics(view.state, marks));
  });
</script>

<script lang="ts" module>
  import { Annotation } from "@codemirror/state";

  const fromOutside = Annotation.define<boolean>();
</script>

<div class={["code", { readonly }]} bind:this={place}></div>

<style>
  .code { border: 1px solid var(--control-line); border-radius: 3px; overflow: hidden; }
  .code:focus-within { outline: 2px solid var(--brand); outline-offset: 1px; }
  .readonly { border-color: var(--line); }
</style>
