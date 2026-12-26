import { dev } from '$app/environment';
import { assert } from '$lib/utils';
import { compile } from 'svelte/compiler';
import { mkdir, opendir, readFile, writeFile } from 'fs/promises';
import type { ServerInit } from '@sveltejs/kit';

export const init: ServerInit = async () => {
	// eslint-disable-next-line no-constant-condition
	if (!dev || true) return;

	const base = './src/convex/email';
	const baseBuild = `${base}/_build`;
	const baseTarget = `${base}/templates`;

	const targets: Promise<unknown>[] = [];

	const walk = async (path: string) => {
		await mkdir(`${baseBuild}${path}`, { recursive: true });

		for await (const entry of await opendir(`${baseTarget}${path}`)) {
			const entryName = entry.name;

			if (entry.isDirectory()) {
				await walk(`${path}${entryName}/`);
			} else if (entry.isFile()) {
				assert(entryName.endsWith('.svelte'));

				const componentName = entryName.substring(0, entryName.length - 7);

				targets.push(
					(async () => {
						const code = await readFile(`${baseTarget}${path}${entryName}`, { encoding: 'utf-8' });

						const result = compile(code, {
							preserveComments: true,
							runes: true,
							generate: 'server',
							filename: entryName
						});
						assert(result.warnings.length === 0);

						const depth = (path.match(/\//g) ?? []).length - 1;

						await Promise.all([
							writeFile(
								`${baseBuild}${path}${componentName}.js`,
								result.js.code.replaceAll(".svelte';", "';")
							),
							writeFile(
								`${baseBuild}${path}${componentName}.d.ts`,
								`import type ${componentName} from "${'../'.repeat(depth)}../templates${path}${componentName}.svelte";

declare const ${componentName}Component: typeof ${componentName};

export default ${componentName}Component;
`
							)
						]);
					})()
				);
			}
		}
	};

	await walk('/');
	await Promise.all(targets);

	console.log('Built emails');
}
