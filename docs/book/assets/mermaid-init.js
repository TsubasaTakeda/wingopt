// mdBook のページ読み込み時に Mermaid 図を描画する(mermaid.min.js の後に読み込む)。
// 暗い配色のテーマでは Mermaid も dark にする。テーマを切り替えたら再読み込みで描き直す。
// 関連:book.toml の additional-js、mermaid.min.js(同梱の Mermaid 11.6.0、MIT)。

(() => {
  const darkThemes = ["ayu", "navy", "coal"];
  const html = document.documentElement;
  const isDark = () => darkThemes.some((t) => html.classList.contains(t));
  const startedDark = isDark();
  mermaid.initialize({ startOnLoad: true, theme: startedDark ? "dark" : "default" });
  new MutationObserver(() => {
    if (isDark() !== startedDark) {
      window.location.reload();
    }
  }).observe(html, { attributes: true, attributeFilter: ["class"] });
})();
