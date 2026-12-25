<script lang="ts">
  import type { Token, Tokens } from "marked";
  import { parse } from "../lib/markdown";

  let { text, open }: { text: string; open: (url: string) => void } = $props();
</script>

{#snippet all(tokens: Token[] | undefined)}
  {#each tokens ?? [] as token, i (i)}{@render one(token)}{/each}
{/snippet}

{#snippet list(list: Tokens.List)}
  <svelte:element this={list.ordered ? "ol" : "ul"} start={list.ordered && list.start !== "" ? list.start : undefined}>
    {#each list.items as item, i (i)}<li>{@render all(item.tokens)}</li>{/each}
  </svelte:element>
{/snippet}

{#snippet table(table: Tokens.Table)}
  <div class="wide">
    <table>
      <thead><tr>{#each table.header as cell, i (i)}<th style:text-align={cell.align ?? "left"}>{@render all(cell.tokens)}</th>{/each}</tr></thead>
      <tbody>
        {#each table.rows as row, r (r)}<tr>{#each row as cell, i (i)}<td style:text-align={cell.align ?? "left"}>{@render all(cell.tokens)}</td>{/each}</tr>{/each}
      </tbody>
    </table>
  </div>
{/snippet}

{#snippet one(token: Token)}
  {#if token.type === "space" || token.type === "def"}
    <!-- Shows nothing. -->
  {:else if token.type === "paragraph"}<p>{@render all(token.tokens)}</p>
  {:else if token.type === "heading"}<h3>{@render all(token.tokens)}</h3>
  {:else if token.type === "strong"}<strong>{@render all(token.tokens)}</strong>
  {:else if token.type === "em"}<em>{@render all(token.tokens)}</em>
  {:else if token.type === "del"}<del>{@render all(token.tokens)}</del>
  {:else if token.type === "codespan"}<code>{token.text}</code>
  {:else if token.type === "code"}<pre><code>{token.text}</code></pre>
  {:else if token.type === "br"}<br />
  {:else if token.type === "hr"}<hr />
  {:else if token.type === "blockquote"}<blockquote>{@render all(token.tokens)}</blockquote>
  {:else if token.type === "checkbox"}{token.checked ? "☑ " : "☐ "}
  {:else if token.type === "list"}
    {@render list(token as Tokens.List)}
  {:else if token.type === "table"}
    {@render table(token as Tokens.Table)}
  {:else if token.type === "link" && token.href.startsWith("https://")}
    <button type="button" class="text link" title={token.href} onclick={() => open(token.href)}>{@render all(token.tokens)}</button>
  {:else if token.type === "link"}{@render all(token.tokens)}
  {:else if token.type === "text" && token.tokens}{@render all(token.tokens)}
  {:else}{"text" in token ? token.text : token.raw}{/if}
{/snippet}

<div class="markdown">{@render all(parse(text))}</div>

<style>
  .markdown { overflow-wrap: anywhere; }
  .markdown :global(:is(p, ul, ol, pre, blockquote, h3, hr)), .wide { margin: 0 0 8px; }
  .markdown > :global(:last-child) { margin-bottom: 0; }
  .markdown :global(:is(ul, ol)) { padding-left: 18px; }
  .markdown :global(li > :is(ul, ol)) { margin-bottom: 0; }
  h3 { font-size: 13px; font-weight: 600; }
  code { font-family: "IBM Plex Mono", monospace; font-size: 12px; background: var(--raised); border-radius: 3px; padding: 1px 4px; }
  pre { overflow-x: auto; background: var(--raised); border-radius: 3px; padding: 8px; }
  pre code { padding: 0; background: none; }
  blockquote { padding-left: 8px; border-left: 2px solid var(--line); }
  hr { border: 0; border-top: 1px solid var(--line); }
  .wide { overflow-x: auto; }
  .link { display: inline; height: auto; padding: 0; white-space: normal; text-align: left; text-decoration: underline; }
</style>
