import { useEffect, useMemo, useRef, useState } from 'react';

const tags = new Set('div span p b strong i em u s sup sub small h1 h2 h3 h4 h5 h6 br hr ul ol li dl dt dd table thead tbody tfoot tr td th blockquote pre code'.split(' '));
const discarded = new Set('script style link meta base iframe object embed img video audio source template form input button select textarea'.split(' '));
const properties = /^(font(-family|-size|-style|-weight)?|color|background-color|text-(align|decoration|indent|transform)|vertical-align|line-height|white-space|display|border(-[a-z-]+)?|margin(-[a-z]+)?|padding(-[a-z]+)?|width|max-width)$/;

function inlineStyle(element: HTMLElement) {
  return Array.from(element.style).filter((property) => properties.test(property))
    .map((property) => [property, element.style.getPropertyValue(property)])
    .filter(([, value]) => !/url\s*\(|@import|expression\s*\(/i.test(value))
    .map(([property, value]) => `${property}:${value}`).join(';');
}

function sanitizedTemplate(html: string) {
  const template = document.createElement('template');
  template.innerHTML = html;
  for (const element of template.content.querySelectorAll('*')) {
    if (!(element instanceof HTMLElement) || discarded.has(element.localName)) { element.remove(); continue; }
    if (!tags.has(element.localName)) { element.replaceWith(...element.childNodes); continue; }
    const style = inlineStyle(element);
    for (const attribute of Array.from(element.attributes)) {
      if (!['title', 'lang', 'colspan', 'rowspan'].includes(attribute.name)) element.removeAttribute(attribute.name);
    }
    if (style) element.setAttribute('style', style);
  }
  return template;
}

export function dictionaryHtmlText(html: string) {
  const template = sanitizedTemplate(html);
  for (const element of template.content.querySelectorAll('div,p,br,li,td,dt,dd,h1,h2,h3,h4,h5,h6')) element.append(' ');
  return template.content.textContent?.replace(/\s+/gu, ' ').trim() ?? '';
}

function htmlDocument(html: string, scrollbarStyle: string) {
  const template = sanitizedTemplate(html);
  return `<!doctype html><html lang="fr"><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'"><style>body{font:16px/1.6 system-ui,sans-serif;color:#222;background:#fff;margin:12px;overflow-wrap:anywhere}table{max-width:100%}pre{white-space:pre-wrap}${scrollbarStyle}</style></head><body>${template.innerHTML}</body></html>`;
}

export function DictionaryHtml({ html, title }: { readonly html: string; readonly title: string }) {
  const frame = useRef<HTMLIFrameElement>(null);
  const [scrollbarStyle, setScrollbarStyle] = useState('');
  useEffect(() => {
    const app = frame.current?.closest('.app');
    if (!app) return;
    const style = getComputedStyle(app);
    function update() {
      const track = style.getPropertyValue('--lx-scrollbar-track'), thumb = style.getPropertyValue('--lx-scrollbar-thumb');
      const hover = style.getPropertyValue('--lx-scrollbar-hover'), active = style.getPropertyValue('--lx-scrollbar-active');
      setScrollbarStyle(`::-webkit-scrollbar{width:12px;height:12px}::-webkit-scrollbar-track,::-webkit-scrollbar-corner{background:${track}}::-webkit-scrollbar-thumb{min-height:32px;border:3px solid ${track};border-radius:9999px;background:${thumb}}::-webkit-scrollbar-thumb:hover{background:${hover}}::-webkit-scrollbar-thumb:active{background:${active}}@supports not selector(::-webkit-scrollbar){html,*{scrollbar-color:${thumb} ${track};scrollbar-width:thin}}`);
    }
    update();
    const observer = new MutationObserver(update);
    observer.observe(app, { attributes: true, attributeFilter: ['data-theme'] });
    return () => observer.disconnect();
  }, []);
  const content = useMemo(() => htmlDocument(html, scrollbarStyle), [html, scrollbarStyle]);
  return <iframe key={scrollbarStyle} ref={frame} className="dictionary-html" sandbox="" title={title} srcDoc={content} />;
}
