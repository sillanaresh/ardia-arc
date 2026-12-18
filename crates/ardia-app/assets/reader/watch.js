(() => {
  const amountOf = (raw) => {
    if (raw === null || raw === undefined) return null;
    if (typeof raw === "number") return Number.isFinite(raw) && raw > 0 ? raw : null;
    const text = String(raw).replace(/[^\d.,]/g, "");
    if (!/\d/.test(text)) return null;
    const at = Math.max(text.lastIndexOf("."), text.lastIndexOf(","));
    const grouped = at < 0 || text.length - at - 1 === 3;
    const number = grouped
      ? Number(text.replace(/[.,]/g, ""))
      : Number(`${text.slice(0, at).replace(/[.,]/g, "")}.${text.slice(at + 1)}`);
    return Number.isFinite(number) && number > 0 ? number : null;
  };
  const shown = (amount, currency, written) => {
    const text = (written || "").replace(/\s+/g, " ").trim();
    if (/\d/.test(text) && text.length <= 40) return text;
    if (currency) {
      try {
        return new Intl.NumberFormat(undefined, { style: "currency", currency }).format(amount);
      } catch (_) {
        return String(amount);
      }
    }
    return String(amount);
  };
  const offers = [];
  const walk = (node, depth) => {
    if (!node || typeof node !== "object" || depth > 8) return;
    if (Array.isArray(node)) {
      node.forEach((item) => walk(item, depth + 1));
      return;
    }
    const type = [].concat(node["@type"] || []).join(" ");
    if (/Offer/.test(type)) offers.push(node);
    for (const key of ["@graph", "mainEntity", "offers", "itemOffered"]) walk(node[key], depth + 1);
  };
  for (const script of document.querySelectorAll('script[type="application/ld+json"]')) {
    try {
      walk(JSON.parse(script.textContent), 0);
    } catch (_) {
      continue;
    }
  }
  let price = null;
  for (const offer of offers) {
    const spec = offer.priceSpecification || {};
    const amount = amountOf(offer.price ?? offer.lowPrice ?? spec.price);
    if (amount) {
      price = { amount, text: shown(amount, offer.priceCurrency || spec.priceCurrency, null) };
      break;
    }
  }
  const SHOWN_PRICES = [
    "#corePrice_feature_div .a-offscreen",
    "#corePriceDisplay_desktop_feature_div .a-offscreen",
    "#apex_desktop .a-price .a-offscreen",
    "#priceblock_dealprice",
    "#priceblock_ourprice",
  ];
  for (const selector of price ? [] : SHOWN_PRICES) {
    const element = document.querySelector(selector);
    const amount = element && amountOf(element.textContent);
    if (amount) {
      price = { amount, text: shown(amount, null, element.textContent) };
      break;
    }
  }
  if (!price) {
    const meta = document.querySelector('meta[property="product:price:amount"], meta[property="og:price:amount"], meta[itemprop="price"]');
    const currency = document.querySelector('meta[property="product:price:currency"], meta[property="og:price:currency"], meta[itemprop="priceCurrency"]');
    const amount = meta && amountOf(meta.getAttribute("content"));
    if (amount) price = { amount, text: shown(amount, currency && currency.getAttribute("content"), null) };
  }
  if (!price) {
    const element = document.querySelector('[itemprop="price"]');
    const amount = element && amountOf(element.getAttribute("content") || element.textContent);
    if (amount) price = { amount, text: shown(amount, null, element.textContent) };
  }
  if (!price) {
    const WRITTEN_PRICE = /^\s*(?:₹|Rs\.?|\$|€|£|¥)\s?\d[\d,]*(?:\.\d{1,2})?\s*$/;
    let best = null;
    for (const element of document.querySelectorAll("body *")) {
      const text = element.children.length ? "" : element.textContent || "";
      if (text.length > 24 || !WRITTEN_PRICE.test(text)) continue;
      const box = element.getBoundingClientRect();
      if (!box.width || !box.height || box.top + window.scrollY > 1400) continue;
      const style = getComputedStyle(element);
      if (style.textDecorationLine.includes("line-through") || style.visibility === "hidden") continue;
      const size = parseFloat(style.fontSize) || 0;
      if (!best || size > best.size) best = { size, text };
    }
    const amount = best && amountOf(best.text);
    if (amount) price = { amount, text: shown(amount, null, best.text) };
  }
  const root = document.querySelector("main, [role=main]") || document.body;
  const lines = root ? root.innerText.split("\n").slice(0, 4000) : [];
  return JSON.stringify({ url: location.href, title: document.title, lines, price });
})()
