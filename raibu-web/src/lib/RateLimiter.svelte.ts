import { useQuery } from 'convex-svelte';
import type { FunctionReference } from 'convex/server';
import {
	calculateRateLimit,
	type RateLimiter as ConvexRateLimiter
} from '@convex-dev/rate-limiter';
import type { ConvexClient } from 'convex/browser';
import { api } from '../convex/_generated/api';
import { identity } from 'lodash-es';
import { browser } from '$app/environment';

type GetValueReturns = Awaited<ReturnType<InstanceType<typeof ConvexRateLimiter>['getValue']>>;
export class RateLimiter<
	LimiterQuery extends FunctionReference<'query', 'public', any, GetValueReturns>
> {
	private forceUpdate = $state(0);
	private timeOffsetMilliseconds = $state(0);
	// eslint-disable-next-line @typescript-eslint/non-nullable-type-assertion-style
	private limiterQuery = $state() as ReturnType<typeof useQuery<LimiterQuery>>;

	public retryAt = $derived.by(() => {
		identity(this.forceUpdate);

		const result = this.calculate();

		return result?.retryAt;
	});
	public isOk = $derived.by(() => {
		identity(this.forceUpdate);

		const result = this.calculate();
		if (result === undefined) return true;

		return result.value >= 0;
	});

	public constructor(
		convexClient: ConvexClient,
		limiterQuery: ReturnType<typeof useQuery<LimiterQuery>>
	) {
		this.limiterQuery = limiterQuery;

		this.refreshTimeOffset(convexClient);

		$effect(() => {
			if (this.isOk || this.retryAt === undefined) return;

			const interval = setTimeout(() => {
				this.forceUpdate += 1;
			}, this.retryAt - Date.now());
			return () => clearTimeout(interval);
		});
	}

	private refreshTimeOffset = (convexClient: ConvexClient) => {
		if (!browser) return;

		const clientTimeMilliseconds = Date.now();

		void convexClient
			.mutation(api.utilFunctions.getServerTime, {})
			.then((serverTimeMilliseconds) => {
				const latency = Date.now() - clientTimeMilliseconds;

				this.timeOffsetMilliseconds = serverTimeMilliseconds - clientTimeMilliseconds - latency / 2;
			});
	};

	private calculate = () => {
		if (this.limiterQuery.data === undefined) return;

		const clientTimeMilliseconds = Date.now();

		const result = calculateRateLimit(
			this.limiterQuery.data,
			this.limiterQuery.data.config,
			clientTimeMilliseconds + this.timeOffsetMilliseconds,
			1
		);

		return {
			...result,
			retryAt:
				result.retryAfter === undefined ? undefined : clientTimeMilliseconds + result.retryAfter
		};
	};
}
