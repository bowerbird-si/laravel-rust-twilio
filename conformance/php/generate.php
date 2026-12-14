<?php

declare(strict_types=1);

/**
 * Generates conformance/fixtures/*.json from laravel-notification-channels/twilio 4.2.0.
 *
 * Uses an in-memory Twilio\Http\Client double; never opens a network socket.
 * Uses synthetic NANP 555-01xx fiction phone numbers, fake SIDs, and example.test URLs only.
 */

use Illuminate\Events\Dispatcher;
use Illuminate\Notifications\Events\NotificationFailed;
use Illuminate\Notifications\Notifiable;
use Illuminate\Notifications\Notification;
use NotificationChannels\Twilio\Exceptions\CouldNotSendNotification;
use NotificationChannels\Twilio\Exceptions\InvalidConfigException;
use NotificationChannels\Twilio\Twilio;
use NotificationChannels\Twilio\TwilioCallMessage;
use NotificationChannels\Twilio\TwilioChannel;
use NotificationChannels\Twilio\TwilioConfig;
use NotificationChannels\Twilio\TwilioContentTemplateMessage;
use NotificationChannels\Twilio\TwilioMmsMessage;
use NotificationChannels\Twilio\TwilioSmsMessage;
use Twilio\Exceptions\RestException;
use Twilio\Http\Client as HttpClient;
use Twilio\Http\Response as HttpResponse;
use Twilio\Rest\Client as TwilioService;

require __DIR__.'/vendor/autoload.php';

const SYNTHETIC_ACCOUNT_SID = 'AC00000000000000000000000000000001';
const SYNTHETIC_AUTH_TOKEN = 'SYNTHETIC-TWILIO-AUTH-TOKEN-0001';
const SYNTHETIC_API_KEY_SID = 'SK00000000000000000000000000000001';
const SYNTHETIC_API_SECRET = 'SYNTHETIC-TWILIO-API-SECRET-0001';
const SYNTHETIC_SERVICE_SID = 'MG00000000000000000000000000000001';
const SYNTHETIC_APP_SID = 'AP00000000000000000000000000000001';
const SYNTHETIC_CONTENT_SID = 'HX00000000000000000000000000000001';
const SYNTHETIC_MESSAGE_SID = 'SM00000000000000000000000000000001';
const SYNTHETIC_CALL_SID = 'CA00000000000000000000000000000001';
const SYNTHETIC_FROM = '+12025550100';
const SYNTHETIC_TO = '+12025550101';
const SYNTHETIC_DEBUG_TO = '+12025550199';
const SYNTHETIC_WHATSAPP_TO = 'whatsapp:+12025550102';
const SYNTHETIC_ALPHA_SENDER = 'ExampleApp';

final class RecordingTwilioHttpClient implements HttpClient
{
    /** @var list<array<string, mixed>> */
    public array $requests = [];

    /** @var list<HttpResponse|\Throwable> */
    private array $queue;

    /**
     * @param  list<HttpResponse|\Throwable>  $responses
     */
    public function __construct(array $responses)
    {
        $this->queue = $responses;
    }

    public function request(
        string $method,
        string $url,
        array $params = [],
        array $data = [],
        array $headers = [],
        ?string $user = null,
        ?string $password = null,
        ?int $timeout = null,
        ?\Twilio\AuthStrategy\AuthStrategy $authStrategy = null
    ): HttpResponse {
        $normalizedData = $data;
        ksort($normalizedData);

        $this->requests[] = [
            'method' => strtoupper($method),
            'url' => $url,
            'auth_user' => $user,
            'auth_password' => $password,
            'data' => $normalizedData === [] ? new stdClass : $normalizedData,
        ];

        $next = array_shift($this->queue);
        if ($next instanceof \Throwable) {
            throw $next;
        }
        if ($next instanceof HttpResponse) {
            return $next;
        }

        return new HttpResponse(201, json_encode(['sid' => SYNTHETIC_MESSAGE_SID, 'status' => 'queued']));
    }
}

/**
 * @param  array<string, mixed>  $configOverrides
 * @param  list<HttpResponse|\Throwable>  $responses
 * @return array{twilio: Twilio, config: TwilioConfig, http: RecordingTwilioHttpClient}
 */
function makeMockTwilio(array $configOverrides = [], array $responses = []): array
{
    $raw = array_merge([
        'enabled' => true,
        'account_sid' => SYNTHETIC_ACCOUNT_SID,
        'auth_token' => SYNTHETIC_AUTH_TOKEN,
        'from' => SYNTHETIC_FROM,
        'shorten_urls' => false,
        'ignored_error_codes' => [21608, 21211, 21614, 21408],
    ], $configOverrides);

    $config = new TwilioConfig($raw);
    $http = new RecordingTwilioHttpClient($responses);

    if ($config->usingUsernamePasswordAuth()) {
        $service = new TwilioService($config->getUsername(), $config->getPassword(), $config->getAccountSid(), null, $http);
    } elseif ($config->usingTokenAuth()) {
        $service = new TwilioService($config->getAccountSid(), $config->getAuthToken(), null, null, $http);
    } else {
        throw InvalidConfigException::missingConfig();
    }

    return [
        'twilio' => new Twilio($service, $config),
        'config' => $config,
        'http' => $http,
    ];
}

function okMessageResponse(): HttpResponse
{
    return new HttpResponse(201, json_encode([
        'sid' => SYNTHETIC_MESSAGE_SID,
        'account_sid' => SYNTHETIC_ACCOUNT_SID,
        'status' => 'queued',
        'to' => SYNTHETIC_TO,
        'from' => SYNTHETIC_FROM,
    ]));
}

function okCallResponse(): HttpResponse
{
    return new HttpResponse(201, json_encode([
        'sid' => SYNTHETIC_CALL_SID,
        'account_sid' => SYNTHETIC_ACCOUNT_SID,
        'status' => 'queued',
        'to' => SYNTHETIC_TO,
        'from' => SYNTHETIC_FROM,
    ]));
}

function errorResponse(int $status, int $code, string $message): HttpResponse
{
    return new HttpResponse($status, json_encode([
        'code' => $code,
        'message' => $message,
        'more_info' => "https://www.twilio.com/docs/errors/{$code}",
        'status' => $status,
    ]));
}

/**
 * @param  callable(): mixed  $fn
 * @return array<string, mixed>
 */
function captureOutcome(callable $fn): array
{
    try {
        $result = $fn();
        $sid = null;
        if (is_object($result) && isset($result->sid)) {
            $sid = $result->sid;
        }

        return [
            'ok' => true,
            'sid' => $sid,
            'skipped' => $result === null,
        ];
    } catch (RestException $e) {
        return [
            'ok' => false,
            'exception' => RestException::class,
            'status' => $e->getStatusCode(),
            'code' => $e->getCode(),
            'message' => $e->getMessage(),
        ];
    } catch (\Throwable $e) {
        return [
            'ok' => false,
            'exception' => $e::class,
            'code' => $e->getCode(),
            'message' => $e->getMessage(),
        ];
    }
}

// =============================================================================
// 1. Config cases (config.json)
// =============================================================================

$configCases = [];

$cfg = new TwilioConfig([]);
$configCases[] = [
    'id' => 'config:defaults',
    'ability' => 'config.defaults',
    'input' => new stdClass,
    'expected' => [
        'enabled' => $cfg->enabled(),
        'using_username_password_auth' => $cfg->usingUsernamePasswordAuth(),
        'using_token_auth' => $cfg->usingTokenAuth(),
        'shorten_urls' => $cfg->isShortenUrlsEnabled(),
        'ignored_error_codes' => $cfg->getIgnoredErrorCodes(),
        'from' => $cfg->getFrom(),
        'alphanumeric_sender' => $cfg->getAlphanumericSender(),
        'service_sid' => $cfg->getServiceSid(),
        'debug_to' => $cfg->getDebugTo(),
    ],
];

$cfgToken = new TwilioConfig([
    'account_sid' => SYNTHETIC_ACCOUNT_SID,
    'auth_token' => SYNTHETIC_AUTH_TOKEN,
]);
$configCases[] = [
    'id' => 'config:auth:token',
    'ability' => 'config.auth_modes',
    'input' => ['mode' => 'token'],
    'expected' => [
        'using_username_password_auth' => $cfgToken->usingUsernamePasswordAuth(),
        'using_token_auth' => $cfgToken->usingTokenAuth(),
    ],
];

$cfgUserPass = new TwilioConfig([
    'account_sid' => SYNTHETIC_ACCOUNT_SID,
    'username' => SYNTHETIC_API_KEY_SID,
    'password' => SYNTHETIC_API_SECRET,
    'auth_token' => SYNTHETIC_AUTH_TOKEN,
]);
$configCases[] = [
    'id' => 'config:auth:username-password-precedence',
    'ability' => 'config.auth_modes',
    'input' => ['mode' => 'username_password_and_token'],
    'expected' => [
        'using_username_password_auth' => $cfgUserPass->usingUsernamePasswordAuth(),
        'using_token_auth' => $cfgUserPass->usingTokenAuth(),
    ],
];

$configCases[] = [
    'id' => 'config:auth:missing-throws',
    'ability' => 'config.auth_modes',
    'input' => ['mode' => 'missing'],
    'expected' => captureOutcome(static fn () => makeMockTwilio([
        'account_sid' => null,
        'auth_token' => null,
        'username' => null,
        'password' => null,
    ])),
];

$cfgIgnored = new TwilioConfig(['ignored_error_codes' => [21211, 21608]]);
$cfgWildcard = new TwilioConfig(['ignored_error_codes' => ['*']]);
$configCases[] = [
    'id' => 'config:ignored-error-codes',
    'ability' => 'config.ignored_error_codes',
    'input' => ['codes' => [21211, 21608, 20003]],
    'expected' => [
        'specific' => [
            '21211' => $cfgIgnored->isIgnoredErrorCode(21211),
            '21608' => $cfgIgnored->isIgnoredErrorCode(21608),
            '20003' => $cfgIgnored->isIgnoredErrorCode(20003),
        ],
        'wildcard' => [
            '21211' => $cfgWildcard->isIgnoredErrorCode(21211),
            '20003' => $cfgWildcard->isIgnoredErrorCode(20003),
        ],
    ],
];

// =============================================================================
// 2. Message & Client wire cases (messages.json)
// =============================================================================

$messageCases = [];

// Basic SMS with whitespace trimming
$mock = makeMockTwilio([], [okMessageResponse()]);
$msg = TwilioSmsMessage::create('  Hello from Twilio  ');
$outcome = captureOutcome(static fn () => $mock['twilio']->sendMessage($msg, SYNTHETIC_TO));
$messageCases[] = [
    'id' => 'sms:basic-trimmed',
    'ability' => 'message.sms',
    'input' => ['content' => '  Hello from Twilio  ', 'to' => SYNTHETIC_TO],
    'expected' => ['outcome' => $outcome, 'requests' => $mock['http']->requests],
];

// SMS with all optional parameters
$mock = makeMockTwilio(['shorten_urls' => true], [okMessageResponse()]);
$msg = (new TwilioSmsMessage('Deployment ready'))
    ->from('+12025550110')
    ->messagingServiceSid(SYNTHETIC_SERVICE_SID)
    ->statusCallback('https://example.test/callbacks/sms')
    ->statusCallbackMethod('POST')
    ->applicationSid(SYNTHETIC_APP_SID)
    ->forceDelivery(true)
    ->maxPrice(0.05)
    ->provideFeedback(true)
    ->validityPeriod(120)
    ->attempt(2)
    ->contentRetention('discard')
    ->addressRetention('obfuscate')
    ->smartEncoded(true)
    ->persistentAction(['geo:37.787890,-122.391664|Office'])
    ->scheduleType('fixed')
    ->sendAt('2026-12-15T12:00:00Z')
    ->sendAsMms(true)
    ->riskCheck('disable');
$outcome = captureOutcome(static fn () => $mock['twilio']->sendMessage($msg, SYNTHETIC_TO));
$messageCases[] = [
    'id' => 'sms:all-options',
    'ability' => 'message.sms',
    'input' => ['scenario' => 'all_options'],
    'expected' => ['outcome' => $outcome, 'requests' => $mock['http']->requests],
];

// SMS with false/zero/empty optional values omitted by PHP truthiness
$mock = makeMockTwilio([], [okMessageResponse()]);
$msg = (new TwilioSmsMessage('Falsy options'))
    ->forceDelivery(false)
    ->provideFeedback(false)
    ->smartEncoded(false)
    ->sendAsMms(false)
    ->validityPeriod(0)
    ->attempt(0)
    ->persistentAction([]);
$outcome = captureOutcome(static fn () => $mock['twilio']->sendMessage($msg, SYNTHETIC_TO));
$messageCases[] = [
    'id' => 'sms:falsy-options-omitted',
    'ability' => 'message.sms',
    'input' => ['scenario' => 'falsy_options'],
    'expected' => ['outcome' => $outcome, 'requests' => $mock['http']->requests],
];

// SMS with messagingServiceSid only (no from)
$mock = makeMockTwilio(['from' => null, 'sms_service_sid' => SYNTHETIC_SERVICE_SID], [okMessageResponse()]);
$msg = TwilioSmsMessage::create('Service SID only');
$outcome = captureOutcome(static fn () => $mock['twilio']->sendMessage($msg, SYNTHETIC_TO));
$messageCases[] = [
    'id' => 'sms:messaging-service-sid-without-from',
    'ability' => 'message.sms_service_sid',
    'input' => ['sms_service_sid' => SYNTHETIC_SERVICE_SID, 'from' => null],
    'expected' => ['outcome' => $outcome, 'requests' => $mock['http']->requests],
];

// SMS with message-level alphanumeric sender (getFrom fallback)
$mock = makeMockTwilio(['from' => null], [okMessageResponse()]);
$msg = TwilioSmsMessage::create('Alpha sender')->sender(SYNTHETIC_ALPHA_SENDER);
$outcome = captureOutcome(static fn () => $mock['twilio']->sendMessage($msg, SYNTHETIC_TO));
$messageCases[] = [
    'id' => 'sms:message-alphanumeric-sender',
    'ability' => 'message.alphanumeric_sender',
    'input' => ['sender' => SYNTHETIC_ALPHA_SENDER],
    'expected' => ['outcome' => $outcome, 'requests' => $mock['http']->requests],
];

// SMS with config alphanumeric sender enabled for notifiable (overrides message from)
$mock = makeMockTwilio(['alphanumeric_sender' => SYNTHETIC_ALPHA_SENDER], [okMessageResponse()]);
$msg = TwilioSmsMessage::create('Config alpha')->from('+12025550111');
$outcome = captureOutcome(static fn () => $mock['twilio']->sendMessage($msg, SYNTHETIC_TO, true));
$messageCases[] = [
    'id' => 'sms:config-alphanumeric-sender-override',
    'ability' => 'message.alphanumeric_sender',
    'input' => ['config_alpha' => SYNTHETIC_ALPHA_SENDER, 'use_alphanumeric_sender' => true],
    'expected' => ['outcome' => $outcome, 'requests' => $mock['http']->requests],
];

// SMS missing both from and messagingServiceSid throws
$mock = makeMockTwilio(['from' => null, 'sms_service_sid' => null], []);
$msg = TwilioSmsMessage::create('No sender');
$outcome = captureOutcome(static fn () => $mock['twilio']->sendMessage($msg, SYNTHETIC_TO));
$messageCases[] = [
    'id' => 'sms:error:missing-from',
    'ability' => 'client.missing_from',
    'input' => ['from' => null, 'sms_service_sid' => null],
    'expected' => ['outcome' => $outcome, 'requests' => $mock['http']->requests],
];

// SMS with debug_to override
$mock = makeMockTwilio(['debug_to' => SYNTHETIC_DEBUG_TO], [okMessageResponse()]);
$msg = TwilioSmsMessage::create('Debug redirect');
$outcome = captureOutcome(static fn () => $mock['twilio']->sendMessage($msg, SYNTHETIC_TO));
$messageCases[] = [
    'id' => 'sms:debug-to-override',
    'ability' => 'config.debug_to',
    'input' => ['to' => SYNTHETIC_TO, 'debug_to' => SYNTHETIC_DEBUG_TO],
    'expected' => ['outcome' => $outcome, 'requests' => $mock['http']->requests],
];

// SMS using username/password (API Key SID + Secret) auth
$mock = makeMockTwilio([
    'username' => SYNTHETIC_API_KEY_SID,
    'password' => SYNTHETIC_API_SECRET,
    'auth_token' => SYNTHETIC_AUTH_TOKEN,
], [okMessageResponse()]);
$msg = TwilioSmsMessage::create('API key auth');
$outcome = captureOutcome(static fn () => $mock['twilio']->sendMessage($msg, SYNTHETIC_TO));
$messageCases[] = [
    'id' => 'sms:auth-api-key',
    'ability' => 'config.auth_modes',
    'input' => ['auth' => 'api_key'],
    'expected' => ['outcome' => $outcome, 'requests' => $mock['http']->requests],
];

// MMS message
$mock = makeMockTwilio([], [okMessageResponse()]);
$msg = (new TwilioMmsMessage('Receipt attached'))
    ->mediaUrl('https://example.test/media/receipt.png')
    ->statusCallback('https://example.test/callbacks/mms');
$outcome = captureOutcome(static fn () => $mock['twilio']->sendMessage($msg, SYNTHETIC_TO));
$messageCases[] = [
    'id' => 'mms:basic',
    'ability' => 'message.mms',
    'input' => ['content' => 'Receipt attached', 'mediaUrl' => 'https://example.test/media/receipt.png'],
    'expected' => ['outcome' => $outcome, 'requests' => $mock['http']->requests],
];

// Content Template message (WhatsApp / Content API)
$mock = makeMockTwilio(['from' => 'whatsapp:+12025550100'], [okMessageResponse()]);
$msg = (new TwilioContentTemplateMessage)
    ->contentSid(SYNTHETIC_CONTENT_SID)
    ->contentVariables(['1' => 'Jane Van Placeholder', '2' => 'Order #42']);
$outcome = captureOutcome(static fn () => $mock['twilio']->sendMessage($msg, SYNTHETIC_WHATSAPP_TO));
$messageCases[] = [
    'id' => 'content-template:basic',
    'ability' => 'message.content_template',
    'input' => [
        'contentSid' => SYNTHETIC_CONTENT_SID,
        'contentVariables' => ['1' => 'Jane Van Placeholder', '2' => 'Order #42'],
    ],
    'expected' => ['outcome' => $outcome, 'requests' => $mock['http']->requests],
];

// Voice call message with all options
$mock = makeMockTwilio([], [okCallResponse()]);
$msg = (new TwilioCallMessage('  https://example.test/twiml/welcome  '))
    ->from('+12025550112')
    ->method('GET')
    ->status(TwilioCallMessage::STATUS_COMPLETED)
    ->fallbackUrl('https://example.test/twiml/fallback')
    ->fallbackMethod('POST')
    ->statusCallback('https://example.test/callbacks/call')
    ->statusCallbackMethod('PUT');
$outcome = captureOutcome(static fn () => $mock['twilio']->sendMessage($msg, SYNTHETIC_TO));
$messageCases[] = [
    'id' => 'call:all-options',
    'ability' => 'message.call',
    'input' => ['url' => '  https://example.test/twiml/welcome  '],
    'expected' => ['outcome' => $outcome, 'requests' => $mock['http']->requests],
];

// Voice call with url() setter and debug_to override
$mock = makeMockTwilio(['debug_to' => SYNTHETIC_DEBUG_TO], [okCallResponse()]);
$msg = TwilioCallMessage::create()->url('https://example.test/twiml/alert');
$outcome = captureOutcome(static fn () => $mock['twilio']->sendMessage($msg, SYNTHETIC_TO));
$messageCases[] = [
    'id' => 'call:url-setter-and-debug-to',
    'ability' => 'message.call',
    'input' => ['url' => 'https://example.test/twiml/alert', 'debug_to' => SYNTHETIC_DEBUG_TO],
    'expected' => ['outcome' => $outcome, 'requests' => $mock['http']->requests],
];

// Voice call missing from throws
$mock = makeMockTwilio(['from' => null], []);
$msg = TwilioCallMessage::create('https://example.test/twiml/alert');
$outcome = captureOutcome(static fn () => $mock['twilio']->sendMessage($msg, SYNTHETIC_TO));
$messageCases[] = [
    'id' => 'call:error:missing-from',
    'ability' => 'client.missing_from',
    'input' => ['from' => null],
    'expected' => ['outcome' => $outcome, 'requests' => $mock['http']->requests],
];

// REST API error 400 with Twilio code 21211
$mock = makeMockTwilio([], [errorResponse(400, 21211, "The 'To' number +12025550101 is not a valid phone number.")]);
$msg = TwilioSmsMessage::create('Invalid target');
$outcome = captureOutcome(static fn () => $mock['twilio']->sendMessage($msg, SYNTHETIC_TO));
$messageCases[] = [
    'id' => 'client:error:http-400-code-21211',
    'ability' => 'client.http_error',
    'input' => ['status' => 400, 'code' => 21211],
    'expected' => ['outcome' => $outcome, 'requests' => $mock['http']->requests],
];

// REST API error 401 unauthorized (code 20003)
$mock = makeMockTwilio([], [errorResponse(401, 20003, 'Authenticate')]);
$msg = TwilioSmsMessage::create('Bad creds');
$outcome = captureOutcome(static fn () => $mock['twilio']->sendMessage($msg, SYNTHETIC_TO));
$messageCases[] = [
    'id' => 'client:error:http-401-code-20003',
    'ability' => 'client.http_error',
    'input' => ['status' => 401, 'code' => 20003],
    'expected' => ['outcome' => $outcome, 'requests' => $mock['http']->requests],
];

// REST API error 429 rate limited (code 20429)
$mock = makeMockTwilio([], [errorResponse(429, 20429, 'Too Many Requests')]);
$msg = TwilioSmsMessage::create('Rate limited');
$outcome = captureOutcome(static fn () => $mock['twilio']->sendMessage($msg, SYNTHETIC_TO));
$messageCases[] = [
    'id' => 'client:error:http-429-code-20429',
    'ability' => 'client.http_error',
    'input' => ['status' => 429, 'code' => 20429],
    'expected' => ['outcome' => $outcome, 'requests' => $mock['http']->requests],
];

// =============================================================================
// 3. Channel cases (channel.json)
// =============================================================================

class SyntheticTwilioNotifiable
{
    use Notifiable;

    public function __construct(
        private readonly ?string $channelClassRoute = null,
        private readonly ?string $twilioRoute = null,
        public ?string $phone_number = null,
        private readonly bool $alpha = false,
    ) {}

    public function routeNotificationFor($driver, $notification = null): mixed
    {
        if ($driver === TwilioChannel::class) {
            return $this->channelClassRoute;
        }
        if ($driver === 'twilio') {
            return $this->twilioRoute;
        }

        return null;
    }

    public function canReceiveAlphanumericSender(): bool
    {
        return $this->alpha;
    }
}

class SyntheticTwilioNotification extends Notification
{
    public function __construct(private readonly mixed $message) {}

    public function toTwilio(mixed $notifiable): mixed
    {
        return $this->message;
    }
}

$channelCases = [];

// Disabled channel skips without dispatching events or HTTP calls
$events = [];
$dispatcher = new Dispatcher;
$dispatcher->listen(NotificationFailed::class, static function (NotificationFailed $e) use (&$events): void {
    $events[] = ['channel' => $e->channel, 'code' => $e->data['exception']->getCode()];
});
$mock = makeMockTwilio(['enabled' => false], []);
$channel = new TwilioChannel($mock['twilio'], $dispatcher);
$outcome = captureOutcome(static fn () => $channel->send(
    new SyntheticTwilioNotifiable(twilioRoute: SYNTHETIC_TO),
    new SyntheticTwilioNotification(TwilioSmsMessage::create('Disabled'))
));
$channelCases[] = [
    'id' => 'channel:disabled-skips',
    'ability' => 'channel.disabled',
    'input' => ['enabled' => false],
    'expected' => ['outcome' => $outcome, 'events' => $events, 'requests' => $mock['http']->requests],
];

// Route via TwilioChannel::class takes precedence over 'twilio' and phone_number
$events = [];
$mock = makeMockTwilio([], [okMessageResponse()]);
$channel = new TwilioChannel($mock['twilio'], $dispatcher);
$outcome = captureOutcome(static fn () => $channel->send(
    new SyntheticTwilioNotifiable(channelClassRoute: '+12025550120', twilioRoute: '+12025550121', phone_number: '+12025550122'),
    new SyntheticTwilioNotification(TwilioSmsMessage::create('Class route'))
));
$channelCases[] = [
    'id' => 'channel:route:class-precedence',
    'ability' => 'channel.routing',
    'input' => ['class_route' => '+12025550120', 'twilio_route' => '+12025550121', 'phone_number' => '+12025550122'],
    'expected' => ['outcome' => $outcome, 'events' => $events, 'requests' => $mock['http']->requests],
];

// Route via 'twilio' driver name
$events = [];
$mock = makeMockTwilio([], [okMessageResponse()]);
$channel = new TwilioChannel($mock['twilio'], $dispatcher);
$outcome = captureOutcome(static fn () => $channel->send(
    new SyntheticTwilioNotifiable(twilioRoute: SYNTHETIC_TO),
    new SyntheticTwilioNotification('Plain string SMS')
));
$channelCases[] = [
    'id' => 'channel:send:string-auto-wrapped',
    'ability' => 'channel.string_message',
    'input' => ['twilio_route' => SYNTHETIC_TO, 'message' => 'Plain string SMS'],
    'expected' => ['outcome' => $outcome, 'events' => $events, 'requests' => $mock['http']->requests],
];

// Route via phone_number attribute + canReceiveAlphanumericSender
$events = [];
$mock = makeMockTwilio(['alphanumeric_sender' => SYNTHETIC_ALPHA_SENDER], [okMessageResponse()]);
$channel = new TwilioChannel($mock['twilio'], $dispatcher);
$outcome = captureOutcome(static fn () => $channel->send(
    new SyntheticTwilioNotifiable(phone_number: '+12025550123', alpha: true),
    new SyntheticTwilioNotification(TwilioSmsMessage::create('Phone attr + alpha'))
));
$channelCases[] = [
    'id' => 'channel:route:phone-number-and-alpha',
    'ability' => 'channel.routing',
    'input' => ['phone_number' => '+12025550123', 'can_receive_alpha' => true],
    'expected' => ['outcome' => $outcome, 'events' => $events, 'requests' => $mock['http']->requests],
];

// Missing receiver dispatches NotificationFailed and rethrows
$events = [];
$mock = makeMockTwilio(['ignored_error_codes' => []], []);
$channel = new TwilioChannel($mock['twilio'], $dispatcher);
$outcome = captureOutcome(static fn () => $channel->send(
    new SyntheticTwilioNotifiable,
    new SyntheticTwilioNotification(TwilioSmsMessage::create('No receiver'))
));
$channelCases[] = [
    'id' => 'channel:error:missing-receiver',
    'ability' => 'channel.missing_receiver',
    'input' => ['receiver' => null],
    'expected' => ['outcome' => $outcome, 'events' => $events, 'requests' => $mock['http']->requests],
];

// Ignored error code dispatches NotificationFailed and suppresses rethrow
$events = [];
$mock = makeMockTwilio(['ignored_error_codes' => [21211]], [
    errorResponse(400, 21211, "The 'To' number +12025550101 is not a valid phone number."),
]);
$channel = new TwilioChannel($mock['twilio'], $dispatcher);
$outcome = captureOutcome(static fn () => $channel->send(
    new SyntheticTwilioNotifiable(twilioRoute: SYNTHETIC_TO),
    new SyntheticTwilioNotification(TwilioSmsMessage::create('Ignored error'))
));
$channelCases[] = [
    'id' => 'channel:error:ignored-code-suppressed',
    'ability' => 'channel.failed_event_and_ignored_codes',
    'input' => ['ignored_error_codes' => [21211], 'api_code' => 21211],
    'expected' => ['outcome' => $outcome, 'events' => $events, 'requests' => $mock['http']->requests],
];

// Wildcard ignored error code suppresses any error after dispatching NotificationFailed
$events = [];
$mock = makeMockTwilio(['ignored_error_codes' => ['*']], [
    errorResponse(401, 20003, 'Authenticate'),
]);
$channel = new TwilioChannel($mock['twilio'], $dispatcher);
$outcome = captureOutcome(static fn () => $channel->send(
    new SyntheticTwilioNotifiable(twilioRoute: SYNTHETIC_TO),
    new SyntheticTwilioNotification(TwilioSmsMessage::create('Wildcard ignored'))
));
$channelCases[] = [
    'id' => 'channel:error:wildcard-ignored-suppressed',
    'ability' => 'channel.failed_event_and_ignored_codes',
    'input' => ['ignored_error_codes' => ['*'], 'api_code' => 20003],
    'expected' => ['outcome' => $outcome, 'events' => $events, 'requests' => $mock['http']->requests],
];

// Non-ignored error dispatches NotificationFailed and rethrows
$events = [];
$mock = makeMockTwilio(['ignored_error_codes' => [21211]], [
    errorResponse(401, 20003, 'Authenticate'),
]);
$channel = new TwilioChannel($mock['twilio'], $dispatcher);
$outcome = captureOutcome(static fn () => $channel->send(
    new SyntheticTwilioNotifiable(twilioRoute: SYNTHETIC_TO),
    new SyntheticTwilioNotification(TwilioSmsMessage::create('Rethrown error'))
));
$channelCases[] = [
    'id' => 'channel:error:non-ignored-rethrown',
    'ability' => 'channel.failed_event_and_ignored_codes',
    'input' => ['ignored_error_codes' => [21211], 'api_code' => 20003],
    'expected' => ['outcome' => $outcome, 'events' => $events, 'requests' => $mock['http']->requests],
];

// =============================================================================
// Write fixture files and manifest
// =============================================================================

$fixturesDir = dirname(__DIR__).'/fixtures';
@mkdir($fixturesDir, 0o755, true);

$files = [
    'config.json' => $configCases,
    'messages.json' => $messageCases,
    'channel.json' => $channelCases,
];

$totalCases = 0;
foreach ($files as $filename => $cases) {
    $totalCases += count($cases);
    file_put_contents(
        $fixturesDir.'/'.$filename,
        json_encode(['cases' => $cases], JSON_PRETTY_PRINT | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES)."\n"
    );
}

$lock = json_decode((string) file_get_contents(__DIR__.'/composer.lock'), true, 512, JSON_THROW_ON_ERROR);
$packages = [];
foreach ($lock['packages'] as $pkg) {
    if (in_array($pkg['name'], [
        'illuminate/events',
        'illuminate/notifications',
        'illuminate/queue',
        'illuminate/support',
        'laravel-notification-channels/twilio',
        'twilio/sdk',
    ], true)) {
        $packages[$pkg['name']] = ltrim((string) $pkg['version'], 'v');
    }
}
ksort($packages);

$manifest = [
    'php' => PHP_MAJOR_VERSION.'.'.PHP_MINOR_VERSION,
    'generator' => 'conformance/php/generate.php',
    'packages' => $packages,
    'cases' => $totalCases,
    'files' => array_keys($files),
];
file_put_contents(
    $fixturesDir.'/manifest.json',
    json_encode($manifest, JSON_PRETTY_PRINT | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES)."\n"
);

fwrite(STDOUT, sprintf("Generated %d conformance cases across %d files.\n", $totalCases, count($files)));
