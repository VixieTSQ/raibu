import { vWorkflowId } from '@convex-dev/workflow';
import { v, type Infer, ConvexError } from 'convex/values';
import { stripeWorkflowPool, createPrice } from '.';
import { internal } from '../_generated/api';
import type { Doc, Id } from '../_generated/dataModel';
import { internalAction, internalMutation } from '../_generated/server';
import { baseActionMod, baseDatabaseMod, type SchedulerCtx, type ReaderCtx, type RunMutationCtx, type WriterCtx } from '../dbUtils';
import { createArgs } from '../dbUtils/args';
import { assert, minuteMilliseconds, unreachable } from '../utils';
import { planSchema, getStripe, stripeUserTask } from './schema';
import { invalidate } from './invalidation';
import { literals, nullable } from 'convex-helpers/validators';
import Stripe from 'stripe';

export const enqueueUserTask = async (
    ctx: WriterCtx & RunMutationCtx & SchedulerCtx,
    userId: Id<'users'>,
    task: Infer<typeof stripeUserTask>
): Promise<Id<"stripeUserTasks">> => {
    {
        const maybeInProgress = await ctx.db.query('stripeUserTasks')
            .withIndex("by_user_id_and_status", (q) =>
                q.eq('userId', userId)
                    .eq('task.status', "inProgress"))
            .unique();


        if (maybeInProgress !== null) {
            if (task.type === "deleteUser" && task.cancelling) {
                if (maybeInProgress.task.status === "inProgress" && maybeInProgress.task.args.type === "deleteUser") {
                    return maybeInProgress._id;
                } else {
                    const expireFunctionId = await ctx.scheduler.runAfter(
                        finishedUserTaskTTLMilliseconds,
                        internal.utilFunctions.deleteRow,
                        { rowId: maybeInProgress._id }
                    );

                    await ctx.db.patch(maybeInProgress._id, {
                        task: {
                            status: "error",
                            error: "An unexpected error occurred",
                            expireFunction: expireFunctionId
                        }
                    });
                }
            } else {
                throw new ConvexError('Rate limited');
            }
        }
    }

    const taskId = await ctx.db.insert('stripeUserTasks', {
        userId,
        task: {
            status: "inProgress",
            isStarted: false,
            args: task
        }
    });

    await tryStartNextUserTaskWorkflow(ctx, userId);

    return taskId
}

const finishedUserTaskTTLMilliseconds = minuteMilliseconds / 2;

const validatedUserTask = v.union(
    v.object({
        type: v.literal('createCustomer'),
        userId: v.id('users'),
        email: v.string()
    }),
    v.object({
        type: v.literal('approveCheckoutSession'),
        forCustomer: v.string(),
        checkoutSessionId: v.string()
    }),
    v.object({
        type: v.literal('deleteCustomer'),
        forCustomer: v.string()
    }),
    v.object({
        type: v.literal('deletePaymentMethod'),
        paymentMethodId: v.string()
    }),
    v.object({
        type: v.literal('setDefaultPaymentMethod'),
        forCustomer: v.string(),
        paymentMethodId: v.string(),
        forSubscription: v.optional(v.string())
    }),
    v.object({
        type: v.literal('cancelSubscription'),
        forCustomer: v.string(),
        subscriptionId: v.string(),
        how: literals('immediate', 'schedule')
    }),
    v.object({
        type: v.literal('uncancelSubscription'),
        forCustomer: v.string(),
        subscriptionId: v.string()
    }),
    v.object({
        type: v.literal('updateSubscription'),
        forCustomer: v.string(),
        subscriptionId: v.string(),
        subscriptionItemId: v.string(),
        plan: planSchema
    }),
    v.object({
        type: v.literal('updateBillingAddress'),
        forCustomer: v.string(),
        billingAddress: v.object({
            country: v.string(),
            line1: v.string(),
            line2: v.optional(v.string()),
            state: v.optional(v.string()),
            city: v.optional(v.string()),
            postalCode: v.optional(v.string())
        })
    }),
    v.object({
        type: v.literal('updateName'),
        forCustomer: v.string(),
        name: v.string()
    }),
    v.object({
        type: v.literal('noOp')
    })
);

export const userTaskWorkflow = stripeWorkflowPool.define({
    args: {
        userId: v.id('users')
    },
    handler: async (step, { userId }): Promise<Infer<typeof userTaskResultingInvalidationSchema> | null> => {
        const task = await step.runMutation(internal.stripe.userTasks.getAndValidateUserTask, {
            userId
        });
        if (task === null) return null;

        return await step.runAction(internal.stripe.userTasks.runUserTask, { task });
    }
});
export const tryStartNextUserTaskWorkflow = async (ctx: RunMutationCtx & ReaderCtx, userId: Id<'users'>) => {
    const stripeTask = await ctx.db.query("stripeUserTasks")
        .withIndex("by_user_id_and_status", (q) => q
            .eq("userId", userId)
            .eq('task.status', "inProgress"))
        .unique();
    if (stripeTask === null || stripeTask.task.status !== 'inProgress' || stripeTask.task.isStarted) {
        return;
    }

    const otherTask = await ctx.db.query("stripeInvalidateTasks")
        .withIndex('by_user_and_resource_id', (q) => q.eq('userId', userId))
        .first();
    if (otherTask !== null) return;

    return await stripeWorkflowPool.start(
        ctx,
        internal.stripe.userTasks.userTaskWorkflow,
        { userId },
        {
            onComplete: internal.stripe.userTasks.onUserTaskFinish,
            context: { taskId: stripeTask._id }
        }
    );
}

const userTaskResultingInvalidationSchema = v.object({
    type: literals('customer', 'paymentMethod', 'invoice'),
    resourceId: v.string()
});
export const runUserTask = internalAction(baseActionMod(createArgs({
    task: validatedUserTask
}), async (_, { task }) => {
    const stripeClient = getStripe();

    if (task.type === 'deletePaymentMethod') {
        await stripeClient.paymentMethods.detach(task.paymentMethodId);

        return { type: "paymentMethod" as const, resourceId: task.paymentMethodId };
    } else if (task.type === 'setDefaultPaymentMethod') {
        const updates = [];

        updates.push(
            stripeClient.customers.update(task.forCustomer, {
                invoice_settings: {
                    default_payment_method: task.paymentMethodId
                }
            })
        );

        if (task.forSubscription !== undefined) {
            updates.push(
                stripeClient.subscriptions.update(task.forSubscription, {
                    default_payment_method: task.paymentMethodId
                })
            );
        }

        await Promise.all(updates);

        return { type: "customer" as const, resourceId: task.forCustomer };
    } else if (task.type === 'cancelSubscription') {
        if (task.how === "immediate") {
            await stripeClient.subscriptions.cancel(task.subscriptionId, {
                invoice_now: true
            });
        } else {
            await stripeClient.subscriptions.update(task.subscriptionId, {
                cancel_at_period_end: true
            });
        }

        return { type: "customer" as const, resourceId: task.forCustomer };
    } else if (task.type === 'uncancelSubscription') {
        await stripeClient.subscriptions.update(task.subscriptionId, {
            cancel_at_period_end: false
        });

        return { type: "customer" as const, resourceId: task.forCustomer };
    } else if (task.type === 'updateSubscription') {
        const priceId = await createPrice(task.plan);

        await stripeClient.subscriptions.update(task.subscriptionId, {
            items: [
                {
                    id: task.subscriptionItemId,
                    price: priceId
                }
            ]
        });

        return { type: "customer" as const, resourceId: task.forCustomer };
    } else if (task.type === 'updateBillingAddress') {
        await stripeClient.customers.update(task.forCustomer, {
            address: task.billingAddress
        });

        return { type: "customer" as const, resourceId: task.forCustomer };
    } else if (task.type === 'updateName') {
        await stripeClient.customers.update(task.forCustomer, {
            name: task.name
        });

        return { type: "customer" as const, resourceId: task.forCustomer };
    } else if (task.type === 'createCustomer') {
        const customer = await stripeClient.customers.create(
            {
                email: task.email,
                metadata: {
                    userId: task.userId
                }
            }
        );

        return { type: "customer" as const, resourceId: customer.id };
    } else if (task.type === 'approveCheckoutSession') {
        let session;
        try {
            session = await stripeClient.checkout.sessions.retrieve(task.checkoutSessionId) as Stripe.Response<Stripe.Checkout.Session> & { current_attempt: { id: string } | null };
        } catch (error) {
            if (error instanceof Stripe.errors.StripeError && error.statusCode === 404) {
                throw new ConvexError("Checkout session does not exist");
            }

            throw error;
        }

        if (session.customer !== task.forCustomer) {
            throw new ConvexError("Checkout session does not exist");
        }

        if (session.current_attempt === null) {
            throw new ConvexError("You have not completed the checkout yet");
        }

        await stripeClient.rawRequest("POST", `/v1/checkout/sessions/${encodeURIComponent(session.id)}/approve`, {
            attempt: session.current_attempt.id
        });

        return { type: "customer" as const, resourceId: task.forCustomer };
    } else if (task.type === 'deleteCustomer') {
        // TODO: What are the semantics here?
        await stripeClient.customers.del(task.forCustomer);

        return { type: "customer" as const, resourceId: task.forCustomer };
    } else if (task.type === 'noOp') {
        return null;
    } else {
        unreachable(task);
    }

    throw new Error();
}));

export const getAndValidateUserTask = internalMutation(
    baseDatabaseMod(
        createArgs({
            userId: v.id('users'),
        }),
        async (ctx, { userId }): Promise<
            Infer<typeof validatedUserTask> |
            null
        > => {
            const task = await ctx.db.query("stripeUserTasks")
                .withIndex("by_user_id_and_status", (q) => q
                    .eq("userId", userId)
                    .eq('task.status', "inProgress"))
                .unique();
            if (task === null) return null;

            assert(task.task.status === "inProgress" && !task.task.isStarted);
            await ctx.db.patch(task._id, {
                task: { status: "inProgress", isStarted: true, args: task.task.args }
            });

            const result = await validateUserTask(ctx, task.userId, task.task.args);

            if (result.status === "error") {
                const expireFunctionId = await ctx.scheduler.runAfter(
                    finishedUserTaskTTLMilliseconds,
                    internal.utilFunctions.deleteRow,
                    { rowId: task._id }
                );

                await ctx.db.patch(task._id, {
                    task: { status: "error", error: result.error, expireFunction: expireFunctionId },
                });

                return null;
            } else {
                return result.task;
            }
        }
    )
);
const validateUserTask = async (ctx: ReaderCtx, userId: Id<'users'>, args: Extract<Doc<'stripeUserTasks'>['task'], { status: "inProgress" }>['args']) => {
    const user = await ctx.db.get(userId);
    if (user === null)
        return { status: 'error' as const, error: 'User does not exist' };

    const customer = await ctx.db.query("customers")
        .withIndex("by_user_id", (q) => q.eq('userId', userId))
        .unique();

    if (args.type === 'createCustomer') {
        if (customer !== null)
            return { status: 'error' as const, error: 'You are already a customer' };

        return {
            status: "success" as const,
            task: {
                type: 'createCustomer' as const,
                userId,
                email: user.email
            }
        };
    } else if (args.type === "deleteUser") {
        if (customer === null) {
            return {
                status: "success" as const,
                task: {
                    type: 'noOp' as const,
                }
            };
        } else {
            return {
                status: "success" as const,
                task: {
                    type: 'deleteCustomer' as const,
                    forCustomer: customer.customerId,
                }
            };
        }
    }


    if (customer === null)
        return { status: 'error' as const, error: 'You must already be a customer' };


    if (args.type === "approveCheckoutSession") {
        const subscription = await ctx.db
            .query('subscriptions')
            .withIndex('by_customer_id', (q) => q.eq('customerId', customer._id))
            .unique();
        if (subscription !== null) {
            return { status: 'error' as const, error: 'You are already subscribed' };
        }

        return {
            status: "success" as const,
            task: {
                type: 'approveCheckoutSession' as const,
                forCustomer: customer.customerId,
                checkoutSessionId: args.checkoutSessionId
            }
        };
    } else if (args.type === 'deletePaymentMethod') {
        const paymentMethod = await ctx.db.get(args.paymentMethodId);
        const subscription = await ctx.db
            .query('subscriptions')
            .withIndex('by_customer_id', (q) => q.eq('customerId', customer._id))
            .unique();

        if (paymentMethod === null || paymentMethod.customerId !== customer.customerId) {
            return { status: 'error' as const, error: 'Payment method does not exist' };
        } else if (paymentMethod.paymentMethodId === subscription?.defaultPaymentMethodId) {
            return { status: 'error' as const, error: 'You cannot delete your default payment method' };
        }

        return {
            status: "success" as const,
            task: {
                type: 'deletePaymentMethod' as const,
                paymentMethodId: paymentMethod.paymentMethodId
            }
        };
    } else if (args.type === 'setDefaultPaymentMethod') {
        const paymentMethod = await ctx.db.get(args.paymentMethodId);
        if (paymentMethod === null || paymentMethod.customerId !== customer.customerId) {
            return { status: 'error' as const, error: 'Payment method does not exist' };
        }

        const subscription = await ctx.db
            .query('subscriptions')
            .withIndex('by_customer_id', (q) => q.eq('customerId', customer._id))
            .unique();

        return {
            status: "success" as const,
            task: {
                type: 'setDefaultPaymentMethod' as const,
                paymentMethodId: paymentMethod.paymentMethodId,
                forCustomer: paymentMethod.customerId,
                forSubscription: subscription?.subscriptionId
            }
        };
    } else if (args.type === 'cancelSubscription') {
        const subscription = await ctx.db
            .query('subscriptions')
            .withIndex('by_customer_id', (q) => q.eq('customerId', customer._id))
            .unique();

        if (subscription === null) {
            return { status: 'error' as const, error: 'You are not subscribed' };
        } else if (subscription.isCancelOnNextRenewal && subscription.status !== "past_due") {
            return {
                status: 'error' as const,
                error: 'Your subscription is already scheduled to be cancelled'
            };
        }

        return {
            status: "success" as const,
            task: {
                type: 'cancelSubscription' as const,
                forCustomer: customer.customerId,
                subscriptionId: subscription.subscriptionId,
                how: subscription.status === "past_due" ? "immediate" as const : "schedule" as const
            }
        };
    } else if (args.type === 'uncancelSubscription') {
        const subscription = await ctx.db
            .query('subscriptions')
            .withIndex('by_customer_id', (q) => q.eq('customerId', customer._id))
            .unique();

        if (subscription === null) {
            return { status: 'error' as const, error: 'You are not subscribed' };
        } else if (!subscription.isCancelOnNextRenewal) {
            return {
                status: 'error' as const,
                error: 'Your subscription is already not scheduled to be cancelled'
            };
        }

        return {
            status: "success" as const,
            task: {
                type: 'uncancelSubscription' as const,
                forCustomer: customer.customerId,
                subscriptionId: subscription.subscriptionId
            }
        };
    } else if (args.type === 'updateSubscription') {
        const subscription = await ctx.db
            .query('subscriptions')
            .withIndex('by_customer_id', (q) => q.eq('customerId', customer._id))
            .unique();

        if (subscription === null) {
            return { status: 'error' as const, error: 'You are not subscribed' };
        }

        const plan = args.plan;
        if (subscription.plan.maxConcurrentViewers === plan.maxConcurrentViewers &&
            subscription.plan.maxConcurrentStreams === plan.maxConcurrentStreams &&
            subscription.plan.maxBitrate === plan.maxBitrate) {
            return { status: 'error' as const, error: 'This plan is identical to your current plan' };
        }

        return {
            status: "success" as const,
            task: {
                type: 'updateSubscription' as const,
                forCustomer: customer.customerId,
                subscriptionId: subscription.subscriptionId,
                subscriptionItemId: subscription.subscriptionItemId,
                plan
            }
        };
    } else if (args.type === 'updateBillingAddress') {
        const address = args.newAddress;
        return {
            status: "success" as const,
            task: {
                type: 'updateBillingAddress' as const,
                billingAddress: {
                    ...address,
                    line1: address.address1,
                    line2: address.address2
                },
                forCustomer: customer.customerId
            }
        };
    } else if (args.type === 'updateName') {
        return {
            status: "success" as const,
            task: {
                type: 'updateName' as const,
                name: args.name,
                forCustomer: customer.customerId
            }
        };
    } else if (args.type === 'noOp') {
        return {
            status: "success" as const,
            task: {
                type: 'noOp' as const,
            }
        };
    } else {
        unreachable(args);
    }

    throw new Error();
};

export const onUserTaskFinish = internalMutation(baseDatabaseMod(
    createArgs({
        workflowId: vWorkflowId,
        result: v.union(
            v.object({
                kind: v.literal("success"),
                returnValue: nullable(userTaskResultingInvalidationSchema),
            }),
            v.object({
                kind: v.literal("failed"),
                error: v.string(),
            }),
            v.object({
                kind: v.literal("canceled"),
            })
        ),
        context: v.object({
            taskId: v.id("stripeUserTasks")
        })
    }), async (ctx, { workflowId, result, context: { taskId } }) => {
        await ctx.scheduler.runAfter(0, internal.stripe.index.cleanupWorkflow, { workflowId })

        const task = await ctx.db.get(taskId)
        if (task === null || task.task.status !== 'inProgress') return;

        {
            const expireFunctionId = await ctx.scheduler.runAfter(
                finishedUserTaskTTLMilliseconds,
                internal.utilFunctions.deleteRow,
                { rowId: task._id }
            );

            if (result.kind === "success") {
                await ctx.db.patch(task._id, {
                    task: {
                        status: "success",
                        expireFunction: expireFunctionId
                    }
                });
            } else {
                await ctx.db.patch(task._id, {
                    task: {
                        status: "error",
                        error: "An unexpected error occurred",
                        expireFunction: expireFunctionId
                    }
                });
            }
        }

        if (result.kind === "success") {
            // Spaghetti with red sauce.

            if (task.task.args.type === "deleteUser") {
                const customer = await ctx.db.query("customers")
                    .withIndex('by_user_id', (q) => q.eq('userId', task.userId))
                    .unique();
                if (customer !== null) {
                    await ctx.db.delete(customer._id);
                }

                await ctx.db.delete(task.userId);
            } else if (result.returnValue !== null) {
                await invalidate(ctx, result.returnValue.type, result.returnValue.resourceId, task.userId)
            }
        } else {
            if (task.task.args.type === "deletePaymentMethod") {
                await invalidate(ctx, "paymentMethod", task.task.args.paymentMethodId, task.userId)
            } else {
                const customer = await ctx.db.query("customers")
                    .withIndex('by_user_id', (q) => q.eq('userId', task.userId))
                    .unique();

                if (customer !== null) {
                    await invalidate(ctx, "customer", customer.customerId, task.userId)
                }
            }
        }
    }
));
