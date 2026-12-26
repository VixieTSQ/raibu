import { Context } from 'runed';
import { Random } from 'random';
import type Stripe from 'stripe';

export const FRIENDLY_ERROR_MESSAGE =
	'Oops. Something went wrong on our side. Our amazing and very beautiful engineers have been notified. But in the meantime, go ahead and try again.';
export const NOT_FOUND_ERROR_MESSAGE = 'This page does not exist.';

export function assert(condition: unknown, message?: string): asserts condition {
	if (!condition) {
		throw new Error(message === undefined ? 'Failed assertion' : `Failed assertion: ${message}`);
	}
}

export const unreachable = (_: never): never => {
	throw new Error('Unreachable statement reached');
};

export const topAlertId = 'topAlert';
export const disableSignupId = 'disableSignup';

export const randomBetween = (max: number, min = 0) => {
	return Math.random() * (max - min) + min;
};

export const minuteMiliseconds = 60 * 1000;
export const hourMiliseconds = minuteMiliseconds * 60;
export const dayMiliseconds = hourMiliseconds * 24;

export const space = (space: number) => {
	const styles = getComputedStyle(document.documentElement);
	const spacing = parseFloat(styles.getPropertyValue('--spacing'));
	const fontSize = parseFloat(styles.fontSize);

	return space * (spacing * fontSize);
};

export const withResolvers = <T>() => {
	let resolve;
	let reject;

	const promise = new Promise<T>((res, rej) => {
		resolve = res;
		reject = rej;
	});

	return {
		promise,
		resolve: resolve as unknown as (value: T | PromiseLike<T>) => void,
		reject: reject as unknown as (reason?: any) => void
	};
};

export const paymentMethodTypes = [
	'card',
	// 'paypal', // TODO: Enable this
	'ideal',
	'bancontact'
] as const satisfies Stripe.Checkout.SessionCreateParams.PaymentMethodType[];

export type Prettify<T> = {
	[K in keyof T]: T[K];
} & {};

export const random = new Context<Random>('random');
export const currency = new Context<{ currency: 'USD' | 'EUR' }>('currency');
