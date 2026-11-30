/**
 * OpenRouterAPI - Client for calling OpenRouter API with OpenAI protocol
 */

// Generous because responses are non-streaming: the entire generation
// (including hidden reasoning tokens) must complete within this window
const DEFAULT_TIMEOUT_MS = 300000;

// Waits before each retry of a retryable failure; the call gives up after the last
export const RETRY_DELAYS_MS = [5000, 20000, 60000, 180000];

/**
 * A failed API call. `blame` says whose failure it is: 'service' (network,
 * provider, account: nothing about this request caused it) or 'request'
 * (this request was refused or could not complete). `retryable` marks the
 * service failures worth repeating unchanged.
 */
export class ApiError extends Error {
    constructor(message, blame, retryable) {
        super(message);
        this.name = 'ApiError';
        this.blame = blame;
        this.retryable = retryable;
    }
}

const SERVICE_RETRYABLE = { blame: 'service', retryable: true };
const SERVICE_FATAL = { blame: 'service', retryable: false };
const REQUEST = { blame: 'request', retryable: false };

// 401 bad key and 402 out of credit need the user; 403 is a moderation
// refusal of this input, so it belongs to the request
const STATUS_CLASS = { 401: SERVICE_FATAL, 402: SERVICE_FATAL, 408: SERVICE_RETRYABLE, 429: SERVICE_RETRYABLE };

export function classifyStatus(status) {
    if (STATUS_CLASS[status]) return STATUS_CLASS[status];
    return status >= 500 ? SERVICE_RETRYABLE : REQUEST;
}

function apiError(message, { blame, retryable }) {
    return new ApiError(`API Error: ${message}`, blame, retryable);
}

/** Resolves after ms; rejects with an AbortError if the signal fires first. */
export function abortableWait(ms, signal) {
    return new Promise((resolve, reject) => {
        const timer = setTimeout(resolve, ms);
        if (!signal) return;
        signal.addEventListener('abort', () => {
            clearTimeout(timer);
            reject(new DOMException('Request aborted', 'AbortError'));
        }, { once: true });
    });
}

/**
 * Run `attempt`, repeating it after each delay while it fails with a
 * retryable ApiError. `wait(delayMs, error)` performs the pause.
 */
export async function withRetries(attempt, delays, wait) {
    for (const delay of delays) {
        try {
            return await attempt();
        } catch (error) {
            if (!(error instanceof ApiError) || !error.retryable) throw error;
            await wait(delay, error);
        }
    }
    return await attempt();
}

export class OpenRouterAPI {
    /** onRetry(error, delayMs) is called before each retry wait. */
    constructor(apiKey, model, onRetry, timeoutMs = DEFAULT_TIMEOUT_MS) {
        if (typeof onRetry !== 'function') {
            throw new Error('OpenRouterAPI: onRetry is required');
        }
        this.onRetry = onRetry;
        if (!apiKey || apiKey.trim() === '') {
            throw new Error('OpenRouterAPI: API key is required');
        }
        this.apiKey = apiKey.trim();
        this.baseURL = 'https://openrouter.ai/api/v1';
        this.model = model;
        this.timeoutMs = timeoutMs;
    }

    /**
     * Build request headers for API call
     */
    buildHeaders() {
        return {
            'Authorization': `Bearer ${this.apiKey}`,
            'Content-Type': 'application/json',
            'HTTP-Referer': window.location.href,
            'X-Title': 'FAI Helpers'
        };
    }

    /**
     * Build request body for chat completion
     */
    buildRequestBody(messages, temperature, maxTokens, reasoning, ignoreProviders = []) {
        const body = {
            model: this.model,
            messages,
            temperature,
            max_tokens: maxTokens,
            // OpenRouter unified reasoning control; models that cannot
            // switch thinking off ignore enabled: false
            reasoning: { enabled: reasoning }
        };
        if (ignoreProviders.length > 0) {
            body.provider = { ignore: ignoreProviders };
        }
        return body;
    }

    /**
     * True for a completed response whose content is empty: the model ended
     * its turn immediately. Retried once on a different provider.
     */
    isEmptyStop(data) {
        const choice = data?.choices?.[0];
        return Boolean(choice) && !choice.error && !choice.message?.content
            && choice.finish_reason === 'stop';
    }

    /**
     * Log request details to console
     */
    logRequest(requestBody, headers, messages) {
        console.log('Request URL:', `${this.baseURL}/chat/completions`);
        console.log('Request headers:', { ...headers, 'Authorization': 'Bearer ***' });
        console.log('Request body:', { ...requestBody, messages: `[${messages.length} messages]` });
        
        console.log('=== PROMPT TO LLM ===');
        console.log('Model:', requestBody.model);
        console.log('Temperature:', requestBody.temperature);
        console.log('Max Tokens:', requestBody.max_tokens);
        console.log('Reasoning:', requestBody.reasoning.enabled);
        if (requestBody.provider) {
            console.log('Provider:', JSON.stringify(requestBody.provider));
        }
        console.log('Messages:', JSON.stringify(messages, null, 2));
        console.log('====================');
    }

    /**
     * Log error response to console
     */
    logErrorResponse(response, errorData) {
        if (errorData) {
            console.error('=== API ERROR RESPONSE ===');
            console.error('Status:', response.status);
            console.error('Error Data:', JSON.stringify(errorData, null, 2));
            console.error('========================');
        } else {
            console.error('=== API ERROR (Non-JSON) ===');
            console.error('Status:', response.status);
            console.error('Status Text:', response.statusText);
            console.error('===========================');
        }
    }

    /**
     * Log successful response to console
     */
    logRawResponse(data) {
        console.log('=== RAW LLM RESPONSE ===');
        console.log(JSON.stringify(data, null, 2));
        console.log('========================');
    }

    logSuccessResponse(data, responseContent) {
        console.log('=== RESPONSE FROM LLM ===');
        console.log('Model Used:', data.model || 'unknown');
        console.log('Usage:', JSON.stringify(data.usage || {}, null, 2));
        console.log('Response Content:', responseContent);
        console.log('==========================');
    }

    /**
     * Handle error response from API
     */
    async handleErrorResponse(response) {
        let errorMessage = `HTTP ${response.status}: ${response.statusText}`;
        let errorData = null;
        
        try {
            errorData = await response.json();
            errorMessage = errorData.error?.message || errorData.message || errorMessage;
        } catch (e) {
            // Response isn't JSON, use status text
        }
        
        this.logErrorResponse(response, errorData);
        throw apiError(errorMessage, classifyStatus(response.status));
    }

    /**
     * Validate response structure
     */
    validateResponse(data) {
        if (!data.choices || !Array.isArray(data.choices) || data.choices.length === 0) {
            throw new Error('API Error: Invalid response structure - no choices array');
        }

        const choice = data.choices[0];
        if (choice.error) {
            const message = choice.error.message || JSON.stringify(choice.error);
            throw apiError(`Provider error in response: ${message}`, SERVICE_RETRYABLE);
        }
        if (!choice.message || !choice.message.content) {
            const detail = `finish_reason=${choice.finish_reason ?? 'none'}, `
                + `native_finish_reason=${choice.native_finish_reason ?? 'none'}, `
                + `message keys=[${Object.keys(choice.message || {}).join(', ')}]`;
            // Reasoning models (e.g. GLM 5.2) can exhaust max_tokens on hidden
            // reasoning, returning finish_reason "length" with empty content
            if (choice.finish_reason === 'length') {
                throw new Error('API Error: Response truncated (finish_reason=length) - '
                    + 'the model ran out of tokens before producing content, '
                    + 'likely spent on reasoning; increase maxTokens');
            }
            if (choice.message?.reasoning) {
                throw new Error(`API Error: Model returned reasoning but no message content (${detail})`);
            }
            throw new Error(`API Error: Empty message content (${detail})`);
        }
    }

    /**
     * Extract content from validated response
     */
    extractResponseContent(data) {
        return data.choices[0].message.content;
    }

    /**
     * Convert fetch failures into API errors: a timeout is charged to the
     * request (a generation too long for the window), a network failure to
     * the service. Aborts and all other errors pass through.
     */
    translateTransportError(error) {
        if (error.name === 'TimeoutError') {
            return apiError(`Request timed out after ${Math.round(this.timeoutMs / 1000)}s`, REQUEST);
        }
        if (error instanceof TypeError) {
            return apiError(`Network failure: ${error.message}`, SERVICE_RETRYABLE);
        }
        if (error.name === 'AbortError') {
            const aborted = new Error('API Error: Request aborted');
            aborted.name = 'AbortError';
            return aborted;
        }
        return error;
    }

    /**
     * Perform the HTTP request to the API
     */
    async performRequest(headers, requestBody, signal) {
        const timeout = AbortSignal.timeout(this.timeoutMs);
        return await fetch(`${this.baseURL}/chat/completions`, {
            method: 'POST',
            headers,
            body: JSON.stringify(requestBody),
            signal: signal ? AbortSignal.any([timeout, signal]) : timeout
        });
    }

    /**
     * One request/response round trip; returns the parsed JSON body
     */
    async requestOnce(headers, messages, temperature, maxTokens, reasoning, ignoreProviders, signal) {
        const requestBody = this.buildRequestBody(messages, temperature, maxTokens, reasoning, ignoreProviders);
        this.logRequest(requestBody, headers, messages);

        let data;
        try {
            const response = await this.performRequest(headers, requestBody, signal);

            if (!response.ok) {
                await this.handleErrorResponse(response);
            }

            // The timeout signal also covers the body read
            data = await response.json();
        } catch (error) {
            throw this.translateTransportError(error);
        }

        this.logRawResponse(data);
        return data;
    }

    /**
     * Token counts from the response. A provider that reports none counts as
     * zero, with a warning, so the paid-for content is still used.
     */
    extractUsage(data) {
        if (!data.usage) {
            console.warn('Response carries no usage; counting zero tokens');
            return { promptTokens: 0, completionTokens: 0 };
        }
        return { promptTokens: data.usage.prompt_tokens, completionTokens: data.usage.completion_tokens };
    }

    /**
     * One validated completion, retried once on another provider when the
     * first returns an empty stop
     */
    async complete(headers, messages, temperature, maxTokens, reasoning, signal) {
        let data = await this.requestOnce(headers, messages, temperature, maxTokens, reasoning, [], signal);

        if (this.isEmptyStop(data) && data.provider) {
            console.warn(`Empty response from provider ${data.provider}; retrying once on another provider`);
            data = await this.requestOnce(headers, messages, temperature, maxTokens, reasoning, [data.provider], signal);
        }

        this.validateResponse(data);
        const content = this.extractResponseContent(data);
        this.logSuccessResponse(data, content);
        return { content, usage: this.extractUsage(data) };
    }

    /**
     * Call the chat completion API. Resolves to { content, usage } where
     * usage is { promptTokens, completionTokens }. Retryable service
     * failures are repeated on RETRY_DELAYS_MS; what still fails rejects
     * with an ApiError.
     */
    async chat(messages, temperature, maxTokens, reasoning, signal) {
        const headers = this.buildHeaders();
        const wait = async (delayMs, error) => {
            this.onRetry(error, delayMs);
            await abortableWait(delayMs, signal);
        };
        return await withRetries(
            () => this.complete(headers, messages, temperature, maxTokens, reasoning, signal),
            RETRY_DELAYS_MS,
            wait
        );
    }
}
