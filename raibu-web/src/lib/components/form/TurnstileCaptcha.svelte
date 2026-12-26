<script module lang="ts">
	import { browser } from '$app/environment';
	import { Context } from 'runed';
	import { PUBLIC_RAIBU_TURNSTILE_SITEKEY } from '$env/static/public';
	import { fieldsContext } from './Form.svelte';
	import { withResolvers } from '$lib/utils';
	import type { Attachment } from 'svelte/attachments';
	import FormError from './FormError.svelte';
	import type { ClassValue } from 'svelte/elements';

	export const turnstileCaptchaContext = new Context<{
		current: Promise<Turnstile.Turnstile> | undefined;
	}>('turnstileCaptcha');

	const getTurnstileCaptchaPromise = () => {
		const context = turnstileCaptchaContext.get();
		if (context.current !== undefined) return context.current;

		context.current = new Promise((resolve, reject) => {
			if (!browser) return;

			{
				const anyWindow = window as Record<string, any>;
				if (anyWindow.turnstile !== undefined) {
					resolve(anyWindow.turnstile);

					return;
				}

				anyWindow.onloadTurnstileCallback = () => {
					clearTimeout(timeoutId);

					resolve(anyWindow.turnstile);
				};
				const timeoutId = setTimeout(() => {
					if (anyWindow.turnstile !== undefined) {
						resolve(anyWindow.turnstile);

						return;
					}

					reject(new Error('Failed to load turnstile Captcha'));
				}, 5000);
			}

			{
				const script = document.createElement('script');

				script.type = 'text/javascript';
				script.src =
					'https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit&onload=onloadTurnstileCallback';
				script.async = true;

				document.head.appendChild(script);
			}
		});

		return context.current;
	};
</script>

<script lang="ts">
	const turnstileCaptchaPromise = getTurnstileCaptchaPromise();

	let turnstileVisible = $state(false);
	const turnstileArgs = {
		sitekey: PUBLIC_RAIBU_TURNSTILE_SITEKEY,
		appearance: 'interaction-only',
		size: 'flexible',
		theme: 'dark',
		language: 'en-us',
		execution: 'execute',
		retry: 'never',
		'refresh-expired': 'never',
		'response-field': false,
		'before-interactive-callback': () => {
			turnstileVisible = true;
		}
	} as const satisfies Turnstile.RenderParameters;

	const {
		name,
		class: classes
	}: {
		name: string;
		class?: ClassValue;
	} = $props();

	const fieldState = fieldsContext.get()[name].state;

	const turnstileCaptchaWidgetPromise = withResolvers<HTMLElement>();
	const turnstileAttachment: (turnstile: Turnstile.Turnstile) => Attachment<HTMLElement> =
		(turnstile) => (node) => {
			const captchaId = turnstile.render(node, turnstileArgs);

			if (captchaId === null || captchaId === undefined) {
				turnstileCaptchaWidgetPromise.reject('Failed to render captcha');
			} else {
				turnstileCaptchaWidgetPromise.resolve(node);
			}

			return () => {
				turnstile.remove(node);
			};
		};

	fieldState.onSubmit = async () => {
		const widget = await turnstileCaptchaWidgetPromise.promise;
		const turnstile = await turnstileCaptchaPromise;

		return await new Promise((resolve) => {
			turnstile.execute(widget, {
				...turnstileArgs,
				callback: (token) => {
					resolve({ result: 'success', value: token });

					turnstile.reset(widget);
					turnstileVisible = false;
				},
				'error-callback': () => {
					resolve({ result: 'failure', error: ['An unknown error with the captcha occurred'] });

					turnstile.reset(widget);
					turnstileVisible = false;
				},
				'timeout-callback': () => {
					resolve({ result: 'failure', error: ['Captcha timed out'] });

					turnstile.reset(widget);
					turnstileVisible = false;
				},
				'unsupported-callback': () => {
					resolve({
						result: 'failure',
						error: ['Turnstile captcha does not support your browser']
					});

					turnstile.reset(widget);
					turnstileVisible = false;
				}
			});
		});
	};
</script>

<div class={classes}>
	<div class={[turnstileVisible && 'mt-4! h-[65px]!', 'mt-0 h-0 transition-[height,margin-top]']}>
		{#await turnstileCaptchaPromise then turnstile}
			<div {@attach turnstileAttachment(turnstile)}></div>
		{/await}
	</div>

	<FormError class="mt-2" errors={fieldState?.errors ?? []} />
</div>
