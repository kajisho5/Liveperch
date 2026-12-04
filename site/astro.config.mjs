// The Liveperch page on GitHub Pages (issue #36). Everything it shows is built into the page:
// no typefaces, scripts or analytics are fetched from elsewhere.
import { defineConfig } from "astro/config";

export default defineConfig({
  site: "https://kajisho5.github.io",
  base: "/Liveperch",
  trailingSlash: "always",
});
