// Rendered by pantheon-scaffold (options.astroSite). Astro reads the pages `pantheon-scaffold site prepare` writes to src/content/docs/.
import { defineCollection } from "astro:content";
import { docsLoader } from "@astrojs/starlight/loaders";
import { docsSchema } from "@astrojs/starlight/schema";

export const collections = {
	docs: defineCollection({ loader: docsLoader(), schema: docsSchema() }),
};
