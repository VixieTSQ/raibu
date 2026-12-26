import type { Infer } from 'convex/values';
import { vWorkflowId, WorkflowManager } from '@convex-dev/workflow';
import { components } from '../_generated/api';
import { getPreset, getPricing } from '../../lib/plan';
import {
	planSchema,
	getStripe,
} from './schema';
import { internalMutation } from '../_generated/server';
import { baseDatabaseMod } from '../dbUtils';
import { createArgs } from '../dbUtils/args';
import { products } from '../env';

export const stripeWorkflowPool = new WorkflowManager(components.stripeWorkflowPool, {
	workpoolOptions: {
		maxParallelism: 25
	}
});

export const cleanupWorkflow = internalMutation(baseDatabaseMod(
	createArgs({
		workflowId: vWorkflowId,
	}), async (ctx, { workflowId }) => {
		const cleanedUp = await stripeWorkflowPool.cleanup(ctx, workflowId);

		if (!cleanedUp) console.warn(`Workflow task ${workflowId} failed to cleanup`);
	}
));

export const createPrice = async (plan: Infer<typeof planSchema>) => {
	const pricing = getPricing(plan);

	const stripe = getStripe();
	const price = await stripe.prices.create({
		unit_amount: Math.ceil(pricing.usd.total * 100),
		currency: 'usd',
		recurring: {
			interval: 'month'
		},
		tax_behavior: 'exclusive',
		currency_options: {
			eur: {
				unit_amount: Math.ceil(pricing.eur.total * 100),
				tax_behavior: 'exclusive'
			}
		},
		product: products[getPreset(plan) ?? 'Custom'](),
		metadata: {
			...plan
		}
	});

	return price.id;
};

// name: `Raibu streaming service ${getName(plan)}`,
// tax_code: 'txcd_10000000',
// default_price_data: {
//     unit_amount: Math.ceil(pricing.usd.total * 100),
//     currency: 'usd',
//     recurring: {
//         interval: 'month'
//     },
//     tax_behavior: 'exclusive',
//     currency_options: {
//         eur: {
//             unit_amount: Math.ceil(pricing.eur.total * 100),
//             tax_behavior: 'exclusive'
//         }
//     }
// }