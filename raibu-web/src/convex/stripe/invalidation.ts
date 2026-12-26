import {
    assert,
    unreachable
} from '../utils';
import { baseActionMod } from '../dbUtils';
import { baseDatabaseMod } from '../dbUtils';
import { createArgs } from '../dbUtils/args';
import type { RunMutationCtx, WriterCtx } from '../dbUtils';
import { type ActionCtx, internalAction, internalMutation } from '../_generated/server';
import { type Infer, v } from 'convex/values';
import { vWorkflowId } from '@convex-dev/workflow';
import { internal } from '../_generated/api';
import type { Id } from '../_generated/dataModel';
import { vResultValidator } from '@convex-dev/workpool';
import { nullable, parse } from 'convex-helpers/validators';
import {
    customerSchema,
    subscriptionSchema,
    paymentMethodSchema,
    invoiceSchema,
    getStripe
} from './schema';
import { stripeWorkflowPool } from '.';
import { tryStartNextUserTaskWorkflow } from './userTasks';
import Stripe from 'stripe';

const customerDataSchema = v.union(
    v.object({
        customerId: v.string(),
        deleted: v.literal(true),
        userId: v.null(),
        fullName: v.null(),
        billingAddress: v.null(),
        subscription: v.null()
    }),
    v.object({
        ...customerSchema,
        userId: v.string(),
        deleted: v.literal(false),
        subscription: nullable(v.object(subscriptionSchema)),
    })
);
export const invalidateCustomerWorkflow = stripeWorkflowPool.define({
    args: {
        stripeCustomerId: v.string()
    },
    handler: async (step, { stripeCustomerId }): Promise<void> => {
        const customerData: Infer<typeof customerDataSchema> = await step.runAction(
            internal.stripe.invalidation.getCustomerDataFromStripe,
            { stripeCustomerId }
        );

        await step.runMutation(
            internal.stripe.invalidation.syncCustomerDataFromStripe,
            { customerData }
        );
    }
});
export const getCustomerDataFromStripe = internalAction(baseActionMod(createArgs({
    stripeCustomerId: v.string()
}), async (_, { stripeCustomerId }) => {
    const stripeClient = getStripe();

    const customer = await stripeClient.customers
        .retrieve(stripeCustomerId, {
            expand: [
                'subscriptions',
                'subscriptions.data.latest_invoice',
                'subscriptions.data.latest_invoice.confirmation_secret'
            ]
        });

    if (customer.deleted) {
        return {
            customerId: customer.id,
            deleted: true as const,

            subscription: null,
            userId: null,
            fullName: null,
            billingAddress: null
        };
    }

    const billingAddress = (() => {
        if (customer.address !== undefined && customer.address !== null) {
            assert(customer.address.country !== null);
            assert(customer.address.line1 !== null);

            return {
                country: customer.address.country,
                address1: customer.address.line1,
                address2: customer.address.line2 ?? undefined,
                city: customer.address.city ?? undefined,
                zone: customer.address.state ?? undefined,
                postalCode: customer.address.postal_code ?? undefined
            };
        } else {
            return null;
        }
    })();

    const subscription = (() => {
        assert(
            customer.subscriptions?.data?.length === 1 ||
            customer.subscriptions?.data?.length === 0
        );
        const subscription = customer.subscriptions?.data?.at(0);

        if (subscription === undefined || subscription.status === 'incomplete') {
            return null;
        } else {
            assert(subscription.items.data.length === 1);
            const item = subscription.items.data.at(0);
            assert(item !== undefined);

            assert(item.price.unit_amount !== null);

            assert(
                subscription.status !== 'canceled' && subscription.status !== 'incomplete_expired'
            );

            assert(
                typeof subscription.default_payment_method === 'string' ||
                subscription.default_payment_method === null
            );
            assert(
                typeof customer.invoice_settings.default_payment_method === 'string' ||
                customer.invoice_settings.default_payment_method === null
            );

            if (subscription.status === 'trialing') subscription.status = 'active';
            if (subscription.status === 'unpaid') subscription.status = 'past_due';
            if (subscription.status === 'paused') subscription.status = 'past_due';

            return {
                subscriptionId: subscription.id,
                subscriptionItemId: item.id,
                status: subscription.status,
                defaultPaymentMethodId: (subscription.default_payment_method ??
                    customer.invoice_settings.default_payment_method) as Id<'paymentMethods'> | null,
                currency: item.price.currency,
                monthlySubtotal: item.price.unit_amount / 100,
                nextRenewalDate: item.current_period_end * 1000,
                isCancelOnNextRenewal: subscription.cancel_at_period_end,
                plan: parse(subscriptionSchema.plan, {
                    maxConcurrentViewers: parseInt(item.price.metadata.maxConcurrentViewers),
                    maxConcurrentStreams: parseInt(item.price.metadata.maxConcurrentStreams),
                    maxBitrate: item.price.metadata.maxBitrate
                })
            };
        }
    })();

    return {
        customerId: customer.id,
        deleted: false as const,
        userId: customer.metadata.userId,
        fullName: customer.name ?? null,
        billingAddress,
        subscription
    };
}, customerDataSchema));
export const syncCustomerDataFromStripe = internalMutation(baseDatabaseMod(createArgs({
    customerData: customerDataSchema
}), async (ctx, { customerData }) => {
    const oldCustomer = await ctx.db
        .query('customers')
        .withIndex('by_customer_id', (q) => q.eq('customerId', customerData.customerId))
        .unique();

    if (customerData.deleted) {
        if (oldCustomer !== null) await ctx.db.delete(oldCustomer._id);

        return;
    };

    const userId = ctx.db.normalizeId('users', customerData.userId);
    if (
        userId === null ||
        await ctx.db.get(userId) === null
    ) return;

    const { deleted: _, subscription, ...customerProperties } = customerData;

    if (oldCustomer === null) {
        const customerId = await ctx.db.insert('customers', {
            ...customerProperties,
            userId
        });

        if (subscription !== null) {
            await ctx.db.insert('subscriptions', { ...subscription, customerId });
        }
    } else {
        await ctx.db.patch(oldCustomer._id, {
            ...customerProperties,
            userId
        });

        const oldSubscription = await ctx.db.query("subscriptions")
            .withIndex("by_customer_id", (q) => q.eq('customerId', oldCustomer._id))
            .unique();

        if (oldSubscription === null && subscription !== null) {
            await ctx.db.insert('subscriptions', { ...subscription, customerId: oldCustomer._id });
        } else if (oldSubscription !== null && subscription === null) {
            await ctx.db.delete(oldSubscription._id);
        } else if (oldSubscription !== null && subscription !== null) {
            await ctx.db.patch(oldSubscription._id, { ...subscription, customerId: oldCustomer._id });
        }
    }
}));

const paymentMethodDataSchema = v.union(
    v.object({
        deleted: v.literal(true),
        customerId: v.null(),
        paymentMethodId: v.string(),
        data: v.null()
    }),
    v.object({
        deleted: v.literal(false),
        ...paymentMethodSchema,
    })
);
export const invalidatePaymentMethodWorkflow = stripeWorkflowPool.define({
    args: {
        stripePaymentMethodId: v.string()
    },
    handler: async (step, { stripePaymentMethodId }): Promise<void> => {
        const paymentMethodData: Infer<typeof paymentMethodDataSchema> = await step.runAction(
            internal.stripe.invalidation.getPaymentMethodDataFromStripe,
            { stripePaymentMethodId }
        );

        await step.runMutation(
            internal.stripe.invalidation.syncPaymentMethodDataFromStripe,
            { paymentMethodData }
        );
    }
});
export const getPaymentMethodDataFromStripe = internalAction(baseActionMod(createArgs({
    stripePaymentMethodId: v.string()
}), async (_, { stripePaymentMethodId }) => {
    const stripeClient = getStripe();

    const paymentMethod = await stripeClient.paymentMethods.retrieve(
        stripePaymentMethodId
    );

    if (
        paymentMethod.customer === null ||
        (paymentMethod.type !== 'card' &&
            paymentMethod.type !== 'paypal' &&
            paymentMethod.type !== 'sepa_debit')
    ) {
        return {
            deleted: true as const,
            customerId: null,
            paymentMethodId: paymentMethod.id,
            data: null
        };
    }
    assert(typeof paymentMethod.customer === "string");

    const data = ((): Infer<(typeof paymentMethodSchema)['data']> => {
        if (paymentMethod.type === 'card') {
            assert(paymentMethod.card !== undefined);
            const card = paymentMethod.card;

            const displayBrand = (() => {
                if (card.display_brand !== null) {
                    switch (card.display_brand) {
                        case "american_express":
                            return "amex";
                        case "cartes_bancaires":
                            return "cartes_bancaires";
                        case "diners_club":
                            return "diners";
                        case "discover":
                            return "discover";
                        case "eftpos_australia":
                            return "eftpos_au";
                        case "jcb":
                            return "jcb";
                        case "mastercard":
                            return "mastercard";
                        case "union_pay":
                            return "unionpay";
                        case "visa":
                            return "visa"
                    }
                }
            })();
            const brand = displayBrand ?? card.brand;

            return {
                type: 'card',
                last4: paymentMethod.card.last4,
                brand
            };
        } else if (paymentMethod.type === 'paypal') {
            assert(paymentMethod.paypal !== undefined);

            return {
                type: 'paypal',
                email: paymentMethod.paypal.payer_email
            };
        } else if (paymentMethod.type === 'sepa_debit') {
            assert(paymentMethod.sepa_debit !== undefined);

            return {
                type: 'sepaDebit',
                last4: paymentMethod.sepa_debit.last4
            };
        }

        unreachable(paymentMethod.type);
        throw new Error();
    })();

    return {
        deleted: false as const,
        customerId: paymentMethod.customer,
        paymentMethodId: paymentMethod.id,
        created: paymentMethod.created * 1000,
        data
    };
}, paymentMethodDataSchema));
export const syncPaymentMethodDataFromStripe = internalMutation(baseDatabaseMod(createArgs({
    paymentMethodData: paymentMethodDataSchema
}), async (ctx, { paymentMethodData }) => {
    const oldPaymentMethod = await ctx.db
        .query('paymentMethods')
        .withIndex('by_payment_method_id', (q) => q.eq('paymentMethodId', paymentMethodData.paymentMethodId))
        .unique();

    if (paymentMethodData.deleted) {
        if (oldPaymentMethod !== null) await ctx.db.delete(oldPaymentMethod._id);

        return;
    }

    const { deleted: _, ...paymentMethodProperties } = paymentMethodData;
    if (oldPaymentMethod === null) {
        // Probably means we could have leaky rows hanging around after the customer is deleted.
        // Which is fine, if it ever becomes a problem we could probably make like a cron job
        // to scan for leaked rows, but I doubt it will.

        await ctx.db.insert('paymentMethods', paymentMethodProperties);
    } else {
        await ctx.db.patch(oldPaymentMethod._id, paymentMethodProperties);
    }
}));

const invoiceDataSchema = v.union(
    v.object({
        deleted: v.literal(true),
        customerId: v.null(),
        invoiceId: v.string(),
        status: v.null(),
        total: v.null(),
        currency: v.null(),
        invoicePdfUrl: v.null(),
        created: v.null()
    }),
    v.object({
        deleted: v.literal(false),
        ...invoiceSchema
    })
);
export const invalidateInvoiceWorkflow = stripeWorkflowPool.define({
    args: {
        stripeInvoiceId: v.string()
    },
    handler: async (step, { stripeInvoiceId }): Promise<void> => {
        const invoiceData: Infer<typeof invoiceDataSchema> = await step.runAction(
            internal.stripe.invalidation.getInvoiceDataFromStripe,
            { stripeInvoiceId }
        );

        await step.runMutation(
            internal.stripe.invalidation.syncInvoiceDataFromStripe,
            { invoiceData }
        );
    }
});
export const getInvoiceDataFromStripe = internalAction(baseActionMod(createArgs({
    stripeInvoiceId: v.string()
}), async (_, { stripeInvoiceId }) => {
    const stripeClient = getStripe();

    const invoice = await stripeClient.invoices.retrieve(
        stripeInvoiceId
    );
    assert(invoice.id !== undefined)

    if (
        invoice.customer === null ||
        (invoice.status !== 'open' && invoice.status !== 'paid')
    ) {
        return {
            deleted: true as const,
            customerId: null,
            invoiceId: invoice.id,
            status: null,
            total: null,
            currency: null,
            invoicePdfUrl: null,
            created: null
        };
    }
    assert(typeof invoice.customer === "string");

    return {
        deleted: false as const,
        customerId: invoice.customer,
        invoiceId: invoice.id,
        status: invoice.status,
        total: invoice.total,
        currency: invoice.currency,
        invoicePdfUrl: invoice.invoice_pdf ?? null,
        created: invoice.created * 1000
    };
}, invoiceDataSchema));
export const syncInvoiceDataFromStripe = internalMutation(baseDatabaseMod(createArgs({
    invoiceData: invoiceDataSchema
}), async (ctx, { invoiceData }) => {
    const oldInvoice = await ctx.db
        .query('invoices')
        .withIndex('by_invoice_id', (q) => q.eq('invoiceId', invoiceData.invoiceId))
        .unique();

    if (invoiceData.deleted) {
        if (oldInvoice !== null) await ctx.db.delete(oldInvoice._id);

        return;
    }

    const { deleted: _, ...invoiceProperties } = invoiceData;

    if (oldInvoice === null) {
        // Probably means we could have leaky rows hanging around after the customer is deleted.
        // Which is fine, if it ever becomes a problem we could probably make like a cron job
        // to scan for leaked rows, but I doubt it will.

        await ctx.db.insert('invoices', invoiceProperties);
    } else {
        await ctx.db.patch(oldInvoice._id, invoiceProperties);
    }
}));

type ResourceTypes = "customer" | "paymentMethod" | "invoice";
const startInvalidationTask = async (ctx: RunMutationCtx, type: ResourceTypes, taskId: Id<'stripeInvalidateTasks'>, resourceId: string) => {
    const options = {
        onComplete: internal.stripe.invalidation.onInvalidationTaskFinish,
        context: { taskId },
        validateAsync: true
    };

    if (type === "customer") {
        await stripeWorkflowPool.start(
            ctx,
            internal.stripe.invalidation.invalidateCustomerWorkflow,
            { stripeCustomerId: resourceId },
            options,

        );
    } else if (type === "paymentMethod") {
        await stripeWorkflowPool.start(
            ctx,
            internal.stripe.invalidation.invalidatePaymentMethodWorkflow,
            { stripePaymentMethodId: resourceId },
            options
        );
    } else if (type === "invoice") {
        await stripeWorkflowPool.start(
            ctx,
            internal.stripe.invalidation.invalidateInvoiceWorkflow,
            { stripeInvoiceId: resourceId },
            options
        );
    }
}
export const onInvalidationTaskFinish = internalMutation(baseDatabaseMod(
    createArgs({
        workflowId: vWorkflowId,
        result: vResultValidator,
        context: v.object({
            taskId: v.id("stripeInvalidateTasks")
        })
    }), async (ctx, { workflowId, result, context: { taskId } }) => {
        await ctx.scheduler.runAfter(0, internal.stripe.index.cleanupWorkflow, { workflowId })

        const task = await ctx.db.get(taskId);
        if (task === null) return;

        if (task.dirty && result.kind !== "failed" && result.kind !== "canceled") {
            await ctx.db.patch(taskId, {
                dirty: false
            });

            await startInvalidationTask(ctx, task.task.type, taskId, task.task.resourceId);
        } else {
            await ctx.db.delete(taskId);

            await tryStartNextUserTaskWorkflow(ctx, task.userId);
        }
    }
));
export const invalidate = async (ctx: WriterCtx & RunMutationCtx, resourceType: ResourceTypes, resourceId: string, userId: Id<'users'>) => {
    const existingTask = await ctx.db.query('stripeInvalidateTasks')
        .withIndex("by_resource_id", (q) => q.eq('task.resourceId', resourceId))
        .unique();

    if (existingTask === null) {
        const taskId = await ctx.db.insert('stripeInvalidateTasks', {
            userId,
            dirty: false,
            task: {
                type: resourceType,
                resourceId
            }
        });

        await startInvalidationTask(ctx, resourceType, taskId, resourceId);
    } else if (!existingTask.dirty) {
        await ctx.db.patch(existingTask._id, {
            dirty: true
        });
    }
}

const eventTypes = {
    customerSelf: [
        'customer.created',
        'customer.deleted',
        'customer.updated'
    ] satisfies Stripe.Event.Type[] as Stripe.Event.Type[],
    customerRelated: [
        'customer.subscription.created',
        'customer.subscription.deleted',
        'customer.subscription.paused',
        'customer.subscription.pending_update_applied',
        'customer.subscription.pending_update_expired',
        'customer.subscription.resumed',
        'customer.subscription.trial_will_end',
        'customer.subscription.updated',
        'invoice.created',
        'invoice.deleted',
        'invoice.finalization_failed',
        'invoice.finalized',
        'invoice.marked_uncollectible',
        'invoice.overdue',
        'invoice.overpaid',
        'invoice.paid',
        'invoice.payment_action_required',
        'invoice.payment_failed',
        'invoice.payment_succeeded',
        'invoice.sent',
        'invoice.upcoming',
        'invoice.updated',
        'invoice.voided',
        'invoice.will_be_due'
    ] satisfies Stripe.Event.Type[] as Stripe.Event.Type[],
    customerRelatedNullable: [
        'checkout.session.async_payment_failed',
        'checkout.session.async_payment_succeeded',
        'checkout.session.completed',
        'checkout.session.expired',
        'customer.tax_id.created',
        'customer.tax_id.deleted',
        'customer.tax_id.updated',
        'payment_intent.amount_capturable_updated',
        'payment_intent.canceled',
        'payment_intent.created',
        'payment_intent.partially_funded',
        'payment_intent.payment_failed',
        'payment_intent.processing',
        'payment_intent.requires_action',
        'payment_intent.succeeded',
        'setup_intent.canceled',
        'setup_intent.created',
        'setup_intent.requires_action',
        'setup_intent.setup_failed',
        'setup_intent.succeeded',
        'payment_method.attached',
        'payment_method.automatically_updated',
        'payment_method.detached',
        'payment_method.updated',
    ] satisfies Stripe.Event.Type[] as Stripe.Event.Type[],
    invoice: [
        'invoice.created',
        'invoice.deleted',
        'invoice.finalization_failed',
        'invoice.finalized',
        'invoice.marked_uncollectible',
        'invoice.overdue',
        'invoice.overpaid',
        'invoice.paid',
        'invoice.payment_action_required',
        'invoice.payment_failed',
        'invoice.payment_succeeded',
        'invoice.sent',
        'invoice.upcoming',
        'invoice.updated',
        'invoice.voided',
        'invoice.will_be_due'
    ] satisfies Stripe.Event.Type[] as Stripe.Event.Type[],
    paymentMethods: [
        'payment_method.attached',
        'payment_method.automatically_updated',
        'payment_method.detached',
        'payment_method.updated',
    ] satisfies Stripe.Event.Type[] as Stripe.Event.Type[]
};
const eventInvalidationTasks = v.union(
    v.object({
        type: v.literal('customer'),
        customerId: v.string(),
        userId: v.string()
    }),
    v.object({
        type: v.literal('customerRelated'),
        customerId: v.string()
    }),
    v.object({
        type: v.literal('invoice'),
        invoiceId: v.string(),
        customerId: v.string()
    }),
    v.object({
        type: v.literal('paymentMethod'),
        paymentMethodId: v.string(),
        customerId: v.string()
    })
)
export const handleEvent = async (ctx: ActionCtx, event: Stripe.Event) => {
    const invalidationTasks: Infer<typeof eventInvalidationTasks>[] = [];

    if (eventTypes.customerSelf.includes(event.type)) {
        const { id, metadata: { userId } } = event.data.object as Stripe.Customer;

        if (userId !== undefined) {
            invalidationTasks.push({ type: "customer", customerId: id, userId });
        }
    }

    if (eventTypes.invoice.includes(event.type)) {
        const { id, customer } = event.data.object as Stripe.Invoice;

        if (id !== undefined) {
            assert(id !== undefined);
            assert(typeof customer === "string");

            invalidationTasks.push({ type: "invoice", invoiceId: id, customerId: customer });
        }
    }

    if (eventTypes.paymentMethods.includes(event.type)) {
        const { id, customer } = event.data.object as Stripe.PaymentMethod;
        assert(typeof customer === "string");

        invalidationTasks.push({ type: "paymentMethod", paymentMethodId: id, customerId: customer });
    }

    if (eventTypes.customerRelated.includes(event.type)) {
        const { customer } = event.data.object as { customer: string };

        invalidationTasks.push({ type: "customerRelated", customerId: customer });
    }

    if (eventTypes.customerRelatedNullable.includes(event.type)) {
        const { customer } = event.data.object as { customer: string | null };

        if (customer !== null) {
            invalidationTasks.push({ type: "customerRelated", customerId: customer });
        }
    }

    await ctx.runMutation(
        internal.stripe.invalidation.handleEventInvalidationTasks,
        { tasks: invalidationTasks }
    );
}
export const handleEventInvalidationTasks = internalMutation(baseDatabaseMod(
    createArgs({
        tasks: v.array(eventInvalidationTasks)
    }), async (ctx, { tasks }) => {
        for (const task of tasks) {
            if (task.type === "customer") {
                const userId = ctx.db.normalizeId('users', task.userId);
                if (userId === null || (await ctx.db.get(userId) === null)) continue;

                await invalidate(ctx, "customer", task.customerId, userId);
            } else {
                const customer = await ctx.db.query("customers")
                    .withIndex('by_customer_id', (q) => q.eq('customerId', task.customerId))
                    .unique();

                if (customer !== null) {
                    if (task.type === "customerRelated") {
                        await invalidate(ctx, "customer", task.customerId, customer.userId);
                    } else if (task.type === "invoice") {
                        await invalidate(ctx, "invoice", task.invoiceId, customer.userId);
                    } else if (task.type === "paymentMethod") {
                        await invalidate(ctx, "paymentMethod", task.paymentMethodId, customer.userId);
                    }
                }
            }
        }
    }
));

export const deleteInvoices = internalMutation(baseDatabaseMod(
    createArgs({
        customerId: v.string()
    }), async (ctx, { customerId }) => {
        const invoices = await ctx.db.query('invoices')
            .withIndex('by_customer_id', (q) => q.eq("customerId", customerId))
            .take(100);

        for (const invoice of invoices) {
            await ctx.db.delete(invoice._id);
        }

        if (invoices.length === 100) {
            await ctx.scheduler.runAfter(
                0,
                internal.stripe.invalidation.deleteInvoices,
                { customerId }
            );
        }
    }
));
export const deletePaymentMethods = internalMutation(baseDatabaseMod(
    createArgs({
        customerId: v.string()
    }), async (ctx, { customerId }) => {
        const paymentMethods = await ctx.db.query('paymentMethods')
            .withIndex('by_customer_id', (q) => q.eq("customerId", customerId))
            .take(100);

        for (const paymentMethod of paymentMethods) {
            await ctx.db.delete(paymentMethod._id);
        }

        if (paymentMethods.length === 100) {
            await ctx.scheduler.runAfter(
                0,
                internal.stripe.invalidation.deletePaymentMethods,
                { customerId }
            );
        }
    }
));
export const deleteInvalidationTasks = internalMutation(baseDatabaseMod(
    createArgs({
        userId: v.id('users')
    }), async (ctx, { userId }) => {
        const invalidationTasks = await ctx.db.query('stripeInvalidateTasks')
            .withIndex('by_user_and_resource_id', (q) => q.eq('userId', userId))
            .take(100);

        for (const paymentMethod of invalidationTasks) {
            await ctx.db.delete(paymentMethod._id);
        }

        if (invalidationTasks.length === 100) {
            await ctx.scheduler.runAfter(
                0,
                internal.stripe.invalidation.deleteInvalidationTasks,
                { userId }
            );
        }
    }
));