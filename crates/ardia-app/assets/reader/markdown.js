((Readability) => {
  const base = document.baseURI;
  const kept = [];
  const absolute = (href) => {
    try {
      return new URL(href, base).href;
    } catch (_) {
      return href;
    }
  };
  const squeeze = (text) => text.replace(/[ \t\r\n\f\v\u00a0]+/g, " ");
  const keep = (text) => {
    kept.push(text);
    return `\u0000${kept.length - 1}\u0000`;
  };
  const fenceFor = (text, mark) => {
    let fence = mark;
    while (text.includes(fence)) fence += mark[0];
    return fence;
  };
  const SKIPPED = new Set(["script", "style", "noscript", "template", "svg", "canvas", "iframe", "object", "embed", "button", "input", "select", "textarea", "form", "dialog"]);
  const BLOCKS = new Set(["div", "section", "article", "main", "header", "footer", "aside", "nav", "details", "summary", "address", "dl", "dd", "dt", "center"]);
  const children = (node, context) => Array.from(node.childNodes, (child) => render(child, context)).join("");
  const wrapped = (text, mark) => {
    const inner = text.trim();
    if (!inner) return text;
    const lead = /^\s/.test(text) ? " " : "";
    const trail = /\s$/.test(text) ? " " : "";
    return `${lead}${mark}${inner}${mark}${trail}`;
  };
  const list = (node, ordered, context) => {
    const start = Number(node.getAttribute("start")) || 1;
    const items = Array.from(node.children).filter((child) => child.tagName === "LI");
    const lines = items.map((item, index) => {
      const marker = ordered ? `${start + index}. ` : "- ";
      const inner = children(item, context).replace(/\n{2,}/g, "\n").trim();
      return marker + inner.split("\n").map((line, at) => (at === 0 ? line : " ".repeat(marker.length) + line)).join("\n");
    });
    return lines.length ? `\n\n${lines.join("\n")}\n\n` : "";
  };
  const table = (node, context) => {
    const rows = Array.from(node.querySelectorAll("tr"))
      .map((row) => Array.from(row.children)
        .filter((cell) => cell.tagName === "TD" || cell.tagName === "TH")
        .map((cell) => squeeze(children(cell, context)).trim().replace(/\|/g, "\\|")))
      .filter((row) => row.some((cell) => cell));
    if (!rows.length) return "";
    const width = Math.max(...rows.map((row) => row.length));
    const padded = (row) => row.concat(Array(width - row.length).fill(""));
    const head = padded(rows[0]);
    const lines = [`| ${head.join(" | ")} |`, `| ${head.map(() => "---").join(" | ")} |`];
    for (const row of rows.slice(1)) lines.push(`| ${padded(row).join(" | ")} |`);
    return `\n\n${lines.join("\n")}\n\n`;
  };
  const render = (node, context) => {
    if (node.nodeType === Node.TEXT_NODE) return squeeze(node.data);
    if (node.nodeType !== Node.ELEMENT_NODE) return "";
    const tag = node.tagName.toLowerCase();
    if (SKIPPED.has(tag) || node.hidden || node.getAttribute("aria-hidden") === "true") return "";
    const level = /^h([1-6])$/.exec(tag);
    if (level) {
      const text = squeeze(children(node, context)).trim();
      return text ? `\n\n${"#".repeat(Number(level[1]))} ${text}\n\n` : "";
    }
    switch (tag) {
      case "p":
        return `\n\n${children(node, context).trim()}\n\n`;
      case "br":
        return "\n";
      case "hr":
        return "\n\n---\n\n";
      case "strong":
      case "b":
        return wrapped(children(node, context), "**");
      case "em":
      case "i":
        return wrapped(children(node, context), "_");
      case "s":
      case "del":
        return wrapped(children(node, context), "~~");
      case "code": {
        const text = node.textContent;
        if (!text.trim()) return "";
        const fence = fenceFor(text, "`");
        const pad = text.startsWith("`") || text.endsWith("`") ? " " : "";
        return keep(`${fence}${pad}${text}${pad}${fence}`);
      }
      case "pre": {
        const text = node.textContent.replace(/\n+$/, "");
        if (!text.trim()) return "";
        const named = node.querySelector("code") || node;
        const language = ((named.className || "").match(/(?:language|lang)-([\w+#-]+)/) || [])[1] || "";
        const fence = fenceFor(text, "```");
        return `\n\n${keep(`${fence}${language}\n${text}\n${fence}`)}\n\n`;
      }
      case "a": {
        const text = squeeze(children(node, context)).trim();
        const href = node.getAttribute("href") || "";
        if (!text) return "";
        if (!href || href.startsWith("#") || /^javascript:/i.test(href)) return text;
        return `[${text}](${absolute(href)})`;
      }
      case "img": {
        const source = node.getAttribute("src") || node.getAttribute("data-src") || "";
        if (!source || source.startsWith("data:")) return "";
        const alt = squeeze(node.getAttribute("alt") || "").trim().replace(/[[\]]/g, "");
        return `![${alt}](${absolute(source)})`;
      }
      case "ul":
        return list(node, false, context);
      case "ol":
        return list(node, true, context);
      case "blockquote": {
        const inner = finish(children(node, context));
        return inner ? `\n\n${inner.split("\n").map((line) => (line ? `> ${line}` : ">")).join("\n")}\n\n` : "";
      }
      case "table":
        return table(node, context);
      case "figcaption": {
        const text = squeeze(children(node, context)).trim();
        return text ? `\n\n_${text}_\n\n` : "";
      }
      case "figure":
      case "picture":
        return `\n\n${children(node, context).trim()}\n\n`;
      default:
        return BLOCKS.has(tag) ? `\n\n${children(node, context)}\n\n` : children(node, context);
    }
  };
  const finish = (text) => text
    .split("\n")
    .map((line) => line.replace(/[ \t]+$/, "").replace(/^ (?=\S)/, ""))
    .join("\n")
    .replace(/\n{3,}/g, "\n\n")
    .trim();
  const restore = (text) => text.replace(/\u0000(\d+)\u0000/g, (_, index) => kept[Number(index)]);
  let article = null;
  try {
    article = new Readability(document.cloneNode(true), { keepClasses: true }).parse();
  } catch (_) {
    article = null;
  }
  let root;
  if (article && article.content && article.length >= 200) {
    root = new DOMParser().parseFromString(article.content, "text/html").body;
  } else {
    article = null;
    root = (document.querySelector("main, [role=main], article") || document.body || document.documentElement).cloneNode(true);
    root.querySelectorAll("nav, footer, header, aside, [role=navigation], [role=banner], [role=contentinfo]").forEach((node) => node.remove());
  }
  const markdown = restore(finish(render(root, {})));
  const title = squeeze((article && article.title) || document.title || "").trim();
  return { title, url: location.href, markdown };
})
