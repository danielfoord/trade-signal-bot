// What Claude writes, taken apart to be shown. Nothing of it is ever used as HTML.

import { Marked, type Token } from "marked";

const marked = new Marked({
  gfm: true,
  breaks: true,
  tokenizer: {
    // "~220 to ~230" is about prices and not struck out: that takes two tildes.
    del: (source) => (source.startsWith("~~") ? false : undefined),
  },
});

export const parse = (text: string): Token[] => marked.lexer(text);
