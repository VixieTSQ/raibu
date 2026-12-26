import { nullable, literals } from 'convex-helpers/validators';
import { v } from 'convex/values';
import type { DataModel } from '../_generated/dataModel';
import { deleteAllIn } from '../utils';
import Stripe from 'stripe';
import { defineTable } from 'convex/server';
import { TableTriggers } from '../dbUtils/triggers';
import { TableAggregate } from '@convex-dev/aggregate';
import { components, internal } from '../_generated/api';
import { getStripePrivateKey } from '../env';

export const billingAddressSchema = v.object({
	country: v.string(),
	address1: v.string(),
	address2: v.optional(v.string()),
	city: v.optional(v.string()),
	zone: v.optional(v.string()),
	postalCode: v.optional(v.string())
});

export const customerSchema = {
	customerId: v.string(),
	userId: v.id('users'),
	fullName: nullable(v.string()),
	billingAddress: nullable(billingAddressSchema)
};
export const customerTableSchema = defineTable({
	...customerSchema,
})
	.index('by_customer_id', ['customerId'])
	.index('by_user_id', ['userId'])
export const customerTableTriggers = new TableTriggers('customers')
	.addDeleteTrigger(async ({ ctx, id }) => {
		const customer = await ctx.db.get(id);
		if (customer === null) return;

		await deleteAllIn(
			ctx,
			ctx.db
				.query('subscriptions')
				.withIndex('by_customer_id', (q) => q.eq('customerId', customer._id))
		);

		await ctx.scheduler.runAfter(
			0,
			internal.stripe.invalidation.deleteInvoices,
			{ customerId: customer.customerId }
		);
		await ctx.scheduler.runAfter(
			0,
			internal.stripe.invalidation.deletePaymentMethods,
			{ customerId: customer.customerId }
		);
	});

export const planSchema = v.object({
	maxConcurrentViewers: literals(80, 125, 200, 300, 500, 800),
	maxConcurrentStreams: literals(1, 2, 3, 6),
	maxBitrate: literals('3000 kbps', '6000 kbps', '8000 kbps')
});

export const stripeUserTask = v.union(
	v.object({
		type: v.literal('deleteUser'),
		cancelling: v.boolean()
	}),
	v.object({
		type: v.literal('createCustomer')
	}),
	v.object({
		type: v.literal('approveCheckoutSession'),
		checkoutSessionId: v.string()
	}),
	v.object({
		type: v.literal('setDefaultPaymentMethod'),
		paymentMethodId: v.id('paymentMethods')
	}),
	v.object({
		type: v.literal('deletePaymentMethod'),
		paymentMethodId: v.id('paymentMethods')
	}),
	v.object({
		type: v.literal('cancelSubscription')
	}),
	v.object({
		type: v.literal('uncancelSubscription')
	}),
	v.object({
		type: v.literal('updateSubscription'),
		plan: planSchema
	}),
	v.object({
		type: v.literal('updateBillingAddress'),
		newAddress: billingAddressSchema
	}),
	v.object({
		type: v.literal('updateName'),
		name: v.string()
	}),
	v.object({
		type: v.literal('noOp')
	})
);
export const stripeUserTasksTableSchema = defineTable({
	userId: v.id('users'),
	task: v.union(
		v.object({
			status: v.literal('inProgress'),
			isStarted: v.boolean(),
			args: stripeUserTask
		}),
		v.object({
			status: v.literal('success'),
			expireFunction: v.id('_scheduled_functions')
		}),
		v.object({
			status: v.literal('error'),
			error: v.string(),
			expireFunction: v.id('_scheduled_functions')
		})
	)
})
	.index('by_user_id_and_status', ['userId', "task.status"])
export const stripeUserTasksTableTriggers = new TableTriggers('stripeUserTasks')
	.addDeleteTrigger(async ({ ctx, id }) => {
		const task = await ctx.db.get(id);

		if (task !== null && task.task.status === "error" || task?.task.status === "success") {
			await ctx.scheduler.cancel(task.task.expireFunction);
		}
	});

export const stripeInvalidateTasksTableSchema = defineTable({
	userId: v.id('users'),
	dirty: v.boolean(),
	task: v.object({
		type: literals('customer', 'invoice', 'paymentMethod'),
		resourceId: v.string()
	})
})
	.index('by_resource_id', ['task.resourceId'])
	.index('by_user_and_resource_id', ['userId', 'task.resourceId']);

export const subscriptionSchema = {
	subscriptionId: v.string(),
	subscriptionItemId: v.string(),
	status: literals('active', "past_due"),
	defaultPaymentMethodId: nullable(v.string()),
	currency: nullable(v.string()),
	monthlySubtotal: v.float64(),
	nextRenewalDate: v.float64(),
	isCancelOnNextRenewal: v.boolean(),
	plan: planSchema
};
export const subscriptionTableSchema = defineTable({
	...subscriptionSchema,
	customerId: v.id('customers')
})
	.index('by_subscription_id', ['subscriptionId'])
	.index('by_customer_id', ['customerId']);

export const aggregatePaymentMethods = new TableAggregate<{
	Namespace: string;
	Key: number;
	DataModel: DataModel;
	TableName: 'paymentMethods';
}>(components.aggregatePaymentMethods, {
	namespace: (doc) => doc.customerId,
	sortKey: (doc) => doc._creationTime
});
export const paymentMethodSchema = {
	paymentMethodId: v.string(),
	customerId: v.string(),
	created: v.float64(),
	data: v.union(
		v.object({
			type: v.literal('card'),
			brand: v.string(),
			last4: v.string()
		}),
		v.object({
			type: v.literal('paypal'),
			email: nullable(v.string())
		}),
		v.object({
			type: v.literal('sepaDebit'),
			last4: nullable(v.string())
		})
	)
};
export const paymentMethodTableSchema = defineTable(paymentMethodSchema)
	.index('by_payment_method_id', ['paymentMethodId'])
	.index('by_customer_id', ['customerId']);
export const paymentMethodTableTriggers = new TableTriggers('paymentMethods')
	.addAggregateTrigger(aggregatePaymentMethods);

export const aggregateInvoices = new TableAggregate<{
	Namespace: string;
	Key: number;
	DataModel: DataModel;
	TableName: 'invoices';
}>(components.aggregateInvoices, {
	namespace: (doc) => doc.customerId,
	sortKey: (doc) => doc._creationTime
});
export const invoiceSchema = {
	invoiceId: v.string(),
	customerId: v.string(),
	status: literals('open', 'paid'),
	total: v.float64(),
	currency: v.string(),
	invoicePdfUrl: nullable(v.string()),
	created: v.float64()
};
export const invoiceTableSchema = defineTable(invoiceSchema)
	.index('by_invoice_id', ['invoiceId'])
	.index('by_customer_id', ['customerId']);
export const invoiceTableTriggers = new TableTriggers('invoices')
	.addAggregateTrigger(aggregateInvoices);

export const getStripe = () => {
	return new Stripe(getStripePrivateKey(), {
		typescript: true,
		apiVersion: '2025-03-31.basil; checkout_manual_approval_preview=v1;' as any
	});
};
