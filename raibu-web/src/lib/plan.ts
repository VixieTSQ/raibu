import type z from 'zod/v4';
import type { plan } from './components/form/schemas';

export type Plan = z.output<typeof plan>;

// TODO: This isn't coherent quite yet.
const usdToEurRate = 0.9; // TODO: Manually pick prices probably.
export const getPricing = (plan: Plan) => {
	let streams = 0;
	if (plan.maxConcurrentStreams === 1) {
		streams = 1;
	} else if (plan.maxConcurrentStreams === 2) {
		streams = 2;
	} else if (plan.maxConcurrentStreams === 3) {
		streams = 3;
	} else if (plan.maxConcurrentStreams === 6) {
		streams = 6.2;
	}

	let viewers = 0;
	if (plan.maxConcurrentViewers === 80) {
		viewers = 2;
	} else if (plan.maxConcurrentViewers === 125) {
		viewers = 2.3;
	} else if (plan.maxConcurrentViewers === 200) {
		viewers = 2.6;
	} else if (plan.maxConcurrentViewers === 300) {
		viewers = 4.1;
	} else if (plan.maxConcurrentViewers === 500) {
		viewers = 6;
	} else if (plan.maxConcurrentViewers === 800) {
		viewers = 9;
	}

	let bitrate = 0;
	if (plan.maxBitrate === '3000 kbps') {
		bitrate = 2;
	} else if (plan.maxBitrate === '6000 kbps') {
		bitrate = 4;
	} else if (plan.maxBitrate === '8000 kbps') {
		bitrate = 7;
	}

	const isPreset = getPreset(plan) !== undefined;
	return {
		usd: getPlanPricingForFeaturePrices(viewers, streams, bitrate, isPreset),
		eur: getPlanPricingForFeaturePrices(
			viewers * usdToEurRate,
			streams * usdToEurRate,
			bitrate * usdToEurRate,
			isPreset
		)
	};
};

const presetDiscountRate = 0.9;
const getPlanPricingForFeaturePrices = (
	viewers: number,
	streams: number,
	bitrate: number,
	isPreset: boolean
) => {
	const subTotal = bitrate + streams + viewers;

	return {
		featuresCost: {
			viewers,
			streams,
			bitrate
		},
		subTotal,
		discount: isPreset ? -(subTotal - subTotal * presetDiscountRate) : undefined,
		total: isPreset ? subTotal * presetDiscountRate : subTotal
	};
};

export const formatPricing = (pricing: ReturnType<typeof getPricing>, currency: 'USD' | 'EUR') => {
	const formatter = new Intl.NumberFormat('en', { style: 'currency', currency });
	const pricingForCurrency = currency === 'EUR' ? pricing.eur : pricing.usd;

	return {
		featuresCost: {
			viewers: formatter.format(pricingForCurrency.featuresCost.viewers),
			streams: formatter.format(pricingForCurrency.featuresCost.streams),
			bitrate: formatter.format(pricingForCurrency.featuresCost.bitrate)
		},
		subtotal: formatter.format(pricingForCurrency.subTotal),
		discount:
			pricingForCurrency.discount === undefined
				? undefined
				: formatter.format(pricingForCurrency.discount),
		total: formatter.format(pricingForCurrency.total)
	};
};

// TODO: Name these
export const presets = [
	{
		name: 'Party Starter',
		plan: {
			maxConcurrentViewers: 80,
			maxConcurrentStreams: 1,
			maxBitrate: '3000 kbps'
		}
	},
	{
		name: 'Tier2',
		plan: {
			maxConcurrentViewers: 300,
			maxConcurrentStreams: 3,
			maxBitrate: '6000 kbps'
		}
	},
	{
		name: 'Tier3',
		plan: {
			maxConcurrentViewers: 800,
			maxConcurrentStreams: 6,
			maxBitrate: '8000 kbps'
		}
	}
] as const;

export const getPreset = (plan: Plan) => {
	return presets.find(
		(preset) =>
			plan.maxConcurrentViewers === preset.plan.maxConcurrentViewers &&
			plan.maxConcurrentStreams === preset.plan.maxConcurrentStreams &&
			plan.maxBitrate === preset.plan.maxBitrate
	)?.name;
};

export const getName = (plan: Plan) => {
	{
		const preset = getPreset(plan);
		if (preset !== undefined) {
			return preset;
		}
	}

	return 'custom plan';
};
