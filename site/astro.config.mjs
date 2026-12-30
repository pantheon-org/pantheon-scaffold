// Rendered by pantheon-scaffold (options.astroSite), the same in every repository. Its values are in site.json; `pantheon-scaffold site
// prepare` turns them into prepared/site.json, with the address, the menu and the title filled in.
import { readFileSync } from "node:fs";
import starlight from "@astrojs/starlight";
import { defineConfig, passthroughImageService } from "astro/config";
import links from "starlight-links-validator";

const prepared = new URL("./prepared/site.json", import.meta.url);
const { starlight: settings, ...site } = JSON.parse(
	readFileSync(prepared, "utf8"),
);

export default defineConfig({
	...site,
	trailingSlash: "always",
	image: { service: passthroughImageService() },
	integrations: [starlight({ ...settings, plugins: [links()] })],
});
