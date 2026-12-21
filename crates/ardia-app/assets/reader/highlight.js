((quotes, mode) => {
  const NAME = "ardia-highlight";
  const AROUND = 32;
  const MOST_CHARACTERS = 10000;
  const MOST_TRIES = 400;
  const SKIPPED = new Set(["SCRIPT", "STYLE", "NOSCRIPT", "TEXTAREA", "TEMPLATE", "SELECT", "OPTION", "svg", "SVG"]);
  const RARE_BLANK = /\s/;
  const isBlank = (code) => code === 32 || (code >= 9 && code <= 13) || code === 160 || (code >= 5760 && RARE_BLANK.test(String.fromCharCode(code)));
  const index = () => {
    const nodes = [];
    const maps = [];
    const root = document.body;
    if (!root) return { nodes, maps, text: "" };
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT, {
      acceptNode: (node) => {
        if (node.nodeType === Node.ELEMENT_NODE) {
          return SKIPPED.has(node.tagName) ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_SKIP;
        }
        return NodeFilter.FILTER_ACCEPT;
      },
    });
    const pieces = [];
    let length = 0;
    let spaced = true;
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const data = node.data;
      const map = new Int32Array(data.length + 1);
      let from = 0;
      for (let i = 0; i < data.length; i += 1) {
        const code = data.charCodeAt(i);
        if (!isBlank(code)) {
          map[i] = length;
          length += 1;
          spaced = false;
        } else if (spaced) {
          map[i] = -1 - length;
          pieces.push(data.slice(from, i));
          from = i + 1;
        } else {
          map[i] = length;
          length += 1;
          spaced = true;
          if (code !== 32) {
            pieces.push(data.slice(from, i), " ");
            from = i + 1;
          }
        }
      }
      pieces.push(data.slice(from));
      map[data.length] = length;
      nodes.push(node);
      maps.push(map);
    }
    return { nodes, maps, text: pieces.join("") };
  };
  const at = (map, offset) => {
    const value = map[offset];
    return value < 0 ? -1 - value : value;
  };
  const boundary = (book, position, after) => {
    let low = 0;
    let high = book.nodes.length - 1;
    let found = -1;
    while (low <= high) {
      const middle = (low + high) >> 1;
      const map = book.maps[middle];
      if (at(map, 0) <= position) {
        found = middle;
        low = middle + 1;
      } else {
        high = middle - 1;
      }
    }
    if (found < 0) return null;
    let node = found;
    while (node < book.nodes.length) {
      const map = book.maps[node];
      for (let i = 0; i < map.length; i += 1) {
        const value = at(map, i);
        if (value >= position && (after || map[i] >= 0 || i === map.length - 1)) {
          return { node: book.nodes[node], offset: i };
        }
      }
      node += 1;
    }
    return null;
  };
  const rangeOf = (book, start, end) => {
    const from = boundary(book, start, false);
    const to = boundary(book, end, true);
    if (!from || !to) return null;
    const range = document.createRange();
    try {
      range.setStart(from.node, from.offset);
      range.setEnd(to.node, to.offset);
    } catch (_) {
      return null;
    }
    return range.collapsed ? null : range;
  };
  const agreement = (left, right, fromEnd) => {
    let same = 0;
    const most = Math.min(left.length, right.length);
    while (same < most) {
      const a = fromEnd ? left[left.length - 1 - same] : left[same];
      const b = fromEnd ? right[right.length - 1 - same] : right[same];
      if (a !== b) break;
      same += 1;
    }
    return same;
  };
  const find = (book, quote) => {
    if (!quote.text) return null;
    let best = -1;
    let bestScore = -1;
    let from = 0;
    for (let tries = 0; tries < MOST_TRIES; tries += 1) {
      const found = book.text.indexOf(quote.text, from);
      if (found < 0) break;
      const before = book.text.slice(Math.max(0, found - AROUND), found);
      const after = book.text.slice(found + quote.text.length, found + quote.text.length + AROUND);
      const score = agreement(before, quote.prefix || "", true) + agreement(after, quote.suffix || "", false);
      if (score > bestScore) {
        best = found;
        bestScore = score;
      }
      from = found + 1;
    }
    return best < 0 ? null : rangeOf(book, best, best + quote.text.length);
  };
  const holds = (range, x, y) =>
    [...range.getClientRects()].some((box) => x >= box.left && x <= box.right && y >= box.top && y <= box.bottom);
  const choose = (event) => {
    const selection = getSelection();
    if (event.button !== 0 || !selection || !selection.isCollapsed) return;
    if (event.target.closest?.("a, button, input, textarea, select, label, summary, [contenteditable]")) return;
    const hit = window.__ardiaHighlightRanges.find((range) => holds(range, event.clientX, event.clientY));
    if (!hit) return;
    selection.removeAllRanges();
    selection.addRange(hit.cloneRange());
  };
  const paint = (ranges) => {
    if (typeof CSS === "undefined" || !CSS.highlights || typeof Highlight === "undefined") return false;
    if (!window.__ardiaHighlightSheet) {
      const sheet = new CSSStyleSheet();
      sheet.replaceSync(`::highlight(${NAME}) { background-color: rgba(255, 214, 10, 0.42); }`);
      window.__ardiaHighlightSheet = sheet;
    }
    const sheet = window.__ardiaHighlightSheet;
    if (!document.adoptedStyleSheets.includes(sheet)) {
      document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
    }
    if (!window.__ardiaHighlightRanges) window.addEventListener("click", choose, true);
    window.__ardiaHighlightRanges = ranges;
    if (ranges.length) {
      CSS.highlights.set(NAME, new Highlight(...ranges));
    } else {
      CSS.highlights.delete(NAME);
    }
    return true;
  };
  const placed = (book) => quotes.map((quote) => ({ quote, range: find(book, quote) }));
  const answer = (value) => JSON.stringify({ url: location.href, title: document.title, ...value });
  const book = index();
  if (mode === "apply") {
    const found = placed(book).filter((item) => item.range);
    const shown = paint(found.map((item) => item.range));
    return answer({ status: shown ? "applied" : "unsupported", found: found.length });
  }
  const selection = getSelection();
  if (!selection || selection.rangeCount === 0 || selection.isCollapsed) {
    return answer({ status: "empty" });
  }
  const chosen = selection.getRangeAt(0);
  const items = placed(book);
  const touched = items.filter(
    (item) =>
      item.range &&
      chosen.compareBoundaryPoints(Range.START_TO_END, item.range) > 0 &&
      chosen.compareBoundaryPoints(Range.END_TO_START, item.range) < 0,
  );
  if (touched.length) {
    const kept = items.filter((item) => item.range && !touched.includes(item));
    paint(kept.map((item) => item.range));
    selection.removeAllRanges();
    return answer({ status: "removed", ids: touched.map((item) => item.quote.id) });
  }
  let first = -1;
  let last = -1;
  for (let i = 0; i < book.nodes.length; i += 1) {
    if (chosen.intersectsNode(book.nodes[i])) {
      if (first < 0) first = i;
      last = i;
    }
  }
  if (first < 0) return answer({ status: "empty" });
  const startOffset = book.nodes[first] === chosen.startContainer ? chosen.startOffset : 0;
  const endOffset = book.nodes[last] === chosen.endContainer ? chosen.endOffset : book.nodes[last].data.length;
  let start = at(book.maps[first], startOffset);
  let end = at(book.maps[last], endOffset);
  while (start < end && book.text[start] === " ") start += 1;
  while (end > start && book.text[end - 1] === " ") end -= 1;
  if (end <= start) return answer({ status: "empty" });
  if (end - start > MOST_CHARACTERS) return answer({ status: "long" });
  const quote = {
    text: book.text.slice(start, end),
    prefix: book.text.slice(Math.max(0, start - AROUND), start),
    suffix: book.text.slice(end, end + AROUND),
  };
  const fresh = rangeOf(book, start, end);
  const ranges = items.filter((item) => item.range).map((item) => item.range);
  if (fresh) ranges.push(fresh);
  if (!paint(ranges)) return answer({ status: "unsupported" });
  selection.removeAllRanges();
  return answer({ status: "added", quote });
})
