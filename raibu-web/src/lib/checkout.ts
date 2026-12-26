import { loadStripe, type Appearance, type Stripe } from '@stripe/stripe-js';
import cascadiaCode from '$lib/fonts/CascadiaCode.woff2';
import { dev } from '$app/environment';
import { Context } from 'runed';
import { PUBLIC_RAIBU_STRIPE_PUBLIC_KEY } from '$env/static/public';

export const stripeContext = new Context<{ value: Promise<Stripe | null> | undefined }>('stripe');
export const getStripe = () => {
	const maybeExisting = stripeContext.get();
	if (maybeExisting.value !== undefined) return maybeExisting.value;

	const stripe = loadStripe(PUBLIC_RAIBU_STRIPE_PUBLIC_KEY, {
		locale: 'en',
		betas: ['custom_checkout_manual_approval_1'],
		developerTools: {
			assistant: {
				enabled: dev
			}
		}
	});
	maybeExisting.value = stripe;

	return stripe;
};

export const createCheckout = async (
	stripe: Stripe,
	fetchClientSecret: () => Promise<string>,
	alt = false
) => {
	return await stripe.initCheckout({
		fetchClientSecret,
		elementsOptions: {
			appearance: getAppearance(alt),
			loader: 'never',
			fonts: dev
				? undefined
				: [
					{
						family: 'Cascadia Code',
						src: `url(${cascadiaCode})`
					}
				]
		}
	});
};

const getAppearance = (alt = false): Appearance => {
	const root = window.getComputedStyle(document.body);

	const spacing = parseFloat(root.getPropertyValue('--spacing'));

	const secondary200 = root.getPropertyValue('--color-secondary-200');
	const secondary300 = root.getPropertyValue('--color-secondary-300');
	const secondary400 = root.getPropertyValue('--color-secondary-400');

	return {
		theme: 'flat',
		variables: {
			fontFamily: root.getPropertyValue('--default-font-family'),

			colorPrimary: root.getPropertyValue('--color-primary-300'),
			colorBackground: alt ? secondary200 : secondary300,

			colorText: root.getPropertyValue('--color-neutral-200'),
			colorDanger: root.getPropertyValue('--color-primary-300'),

			borderRadius: `${spacing}rem`,

			fontSizeXs: root.getPropertyValue('--text-xs'),
			fontSizeSm: root.getPropertyValue('--text-sm'),
			fontSizeBase: root.getPropertyValue('--text-base'),
			fontSizeLg: root.getPropertyValue('--text-lg'),
			fontSizeXl: root.getPropertyValue('--text-xl'),

			fontLineHeight: `${spacing * 6}rem`,

			spacingUnit: `${spacing}rem`,

			spacingGridColumn: `${spacing * 4}rem`,

			focusOutline: `solid 1px ${root.getPropertyValue('--color-neutral-200')}`,
			focusBoxShadow: 'none'
		},
		rules: {
			'.AccordionItem': {
				backgroundColor: alt ? secondary300 : secondary400,
				fontSize: root.getPropertyValue('--text-base'),
				borderRadius: `${spacing * 3}rem`,
				borderColor: root.getPropertyValue('--color-transparent')
			},

			'.Label': {
				fontSize: root.getPropertyValue('--text-base'),
				fontWeight: root.getPropertyValue('--font-weight-medium'),
				letterSpacing: root.getPropertyValue('--tracking-wide'),
				marginBottom: `${2 * spacing}rem`
			},
			'.Input': {
				fontSize: root.getPropertyValue('--text-sm'),
				padding: `${3.5 * spacing}rem`
			},
			'.Input--invalid': {
				color: root.getPropertyValue('--color-neutral-200'),
				boxShadow: 'none'
			},
			'.Error': {
				marginTop: `${2 * spacing}rem`
			}
		}
	};
};
