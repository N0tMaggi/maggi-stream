import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { parseSync } from "vite";
import { expect, it } from "vitest";

const APPS = join(import.meta.dirname, "../../..");
const SOURCES = ["web/src", "desktop/src"];
/** Attributes and properties of components in this app that end up on the screen or in a screen reader. */
const TEXT_ATTRIBUTES = /^(aria-(label|valuetext|description|roledescription)|label|title|alt|placeholder|description|message|text)$/;
/** The same in every language. */
const NEUTRAL = /maggi-stream|https?:\/\/\S+/g;

interface Node {
  type: string;
  [key: string]: unknown;
}

const isNode = (value: unknown): value is Node => typeof value === "object" && value !== null && "type" in value;
const hasWords = (text: string): boolean => /\p{L}{2,}/u.test(text.replace(NEUTRAL, ""));

function children(node: Node): Node[] {
  return Object.values(node).flatMap((value) => (Array.isArray(value) ? value : [value])).filter(isNode);
}

/** Texts an expression can result in. Conditions, keys and arguments do not count. */
function results(node: Node): string[] {
  switch (node.type) {
    case "Literal":
      return typeof node.value === "string" ? [node.value] : [];
    case "TemplateLiteral":
      return [
        ...(node.quasis as { value: { cooked: string } }[]).map(({ value }) => value.cooked),
        ...(node.expressions as Node[]).flatMap(results),
      ];
    case "JSXExpressionContainer":
      return results(node.expression as Node);
    case "ConditionalExpression":
      return [node.consequent, node.alternate].filter(isNode).flatMap(results);
    case "LogicalExpression":
      return [node.left, node.right].filter(isNode).flatMap(results);
    default:
      return [];
  }
}

function visibleTexts(node: Node): string[] {
  const own = (() => {
    switch (node.type) {
      case "JSXText":
        return [String(node.value)];
      case "JSXAttribute":
        return TEXT_ATTRIBUTES.test(String((node.name as Node).name)) && isNode(node.value) ? results(node.value) : [];
      case "JSXElement":
      case "JSXFragment":
        return (node.children as Node[]).filter(({ type }) => type === "JSXExpressionContainer").flatMap(results);
      case "CallExpression":
        return (node.callee as Node).name === "toast" ? (node.arguments as Node[]).flatMap(results) : [];
      default:
        return [];
    }
  })();
  return [...own.filter(hasWords).map((text) => text.trim()), ...children(node).flatMap(visibleTexts)];
}

const textsIn = (name: string, code: string): string[] => {
  const { program, errors } = parseSync(name, code);
  expect(errors, name).toEqual([]);
  return visibleTexts(program as unknown as Node);
};

it("finds texts in elements, attributes and toasts", () => {
  const code = `<p title={a ? "Uno" : t.x}>Due {b && "Tre"} {f("no")}</p>; toast(\`Quattro \${n}\`); <i className="no" />;`;
  expect(textsIn("sample.tsx", code).sort()).toEqual(["Due", "Quattro", "Tre", "Uno"]);
});

it("keeps every visible text in the catalogue", () => {
  const files = SOURCES
    .flatMap((source) => readdirSync(join(APPS, source), { recursive: true, encoding: "utf8" }).map((file) => join(source, file)))
    .filter((file) => /\.tsx?$/.test(file) && !/\.test\.tsx?$/.test(file) && !/src[\\/](dev|test)[\\/]/.test(file));
  expect(files.length).toBeGreaterThan(50);
  const found = files.flatMap((file) => textsIn(file, readFileSync(join(APPS, file), "utf8")).map((text) => `${file}: ${text}`));
  expect(found).toEqual([]);
});
