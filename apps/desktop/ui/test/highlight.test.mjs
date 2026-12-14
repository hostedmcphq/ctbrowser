// highlight.ts: view source's colours (iOS SourceHighlighter's cases, Android's algorithm).
import { test } from "node:test";
import assert from "node:assert/strict";

const { highlight, splitLines } = await import("../dist/highlight.js");

/** Per line, the coloured runs as "text:kind" (plain text left out), as iOS's `shown`. */
function shown(source) {
  return splitLines(highlight(source)).map((line) => line.filter((s) => s.kind !== "text").map((s) => `${s.text}:${s.kind}`));
}

test("tags_attributes_and_values", () => {
  assert.deepEqual(shown('<a href="x">t</a>'), [["<a:tag", "href:attr", '"x":value', ">:tag", "</a>:tag"]]);
});

test("single_quoted_values", () => {
  assert.deepEqual(shown("<img alt='single'/>"), [["<img:tag", "alt:attr", "'single':value", "/>:tag"]]);
});

test("a_comment_runs_over_lines", () => {
  assert.deepEqual(shown("<!-- one\ntwo\nthree -->\n<p>"), [["<!-- one:comment"], ["two:comment"], ["three -->:comment"], ["<p>:tag"]]);
});

test("a_tag_runs_over_lines", () => {
  assert.deepEqual(shown('<div\n  class="a\nb">'), [["<div:tag"], ["class:attr", '"a:value'], ['b":value', ">:tag"]]);
});

test("scripts_and_styles_are_text", () => {
  assert.deepEqual(shown("<script>if (a<b) x='<p>'</script>"), [["<script>:tag", "</script>:tag"]]);
  assert.deepEqual(shown("<style>a>b{}</STYLE>"), [["<style>:tag", "</STYLE>:tag"]]);
  const body = highlight("<script>window.__ct_pwned=1</script>").find((s) => s.kind === "text");
  assert.equal(body.text, "window.__ct_pwned=1");
});

test("the_doctype_is_a_tag", () => {
  assert.deepEqual(shown("<!doctype html>\n"), [["<!doctype html>:tag"], []]);
});

test("every_character_is_kept", () => {
  const source = '<p class=a>x &amp; <b>y</b></p>\n<!-- c --> z <';
  assert.equal(highlight(source).map((s) => s.text).join(""), source);
});
