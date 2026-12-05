<?php

// Generates `signed_global_ids.json` with the PHP package's own `Verifier`, so the Rust tests can
// check that both sign and verify the same tokens. Run it from the repository's root, next to a
// checkout of the PHP package:
//
//     php tests/fixtures/generate.php ../globalid-laravel-php > tests/fixtures/signed_global_ids.json

$package = $argv[1] ?? 'globalid-laravel-php';

require "{$package}/src/Verifier.php";

use Tonysm\GlobalId\Verifier;

// `SignedGlobalId::deriveKey`, which is private...
function deriveKey(string $appKey): string
{
    if (str_starts_with($appKey, 'base64:')) {
        $appKey = base64_decode(substr($appKey, 7));
    }

    return hash_pbkdf2('sha256', $appKey, 'signed_global_ids', 100, 64);
}

function verifier(string $appKey): Verifier
{
    return new Verifier(keyResolver: fn () => deriveKey($appKey), salt: 'signed_global_ids');
}

$appKey = 'base64:'.base64_encode(implode('', array_map('chr', range(1, 32))));
$previousKey = 'a-plain-previous-key';

$cases = [
    ['sgid' => 'gid://laravel/person/1', 'purpose' => 'default', 'expires_at' => null, 'key' => $appKey],
    ['sgid' => 'gid://laravel/person/1', 'purpose' => 'rich-text', 'expires_at' => '2099-01-01T00:00:00Z', 'key' => $appKey],
    ['sgid' => 'gid://laravel/person_handle/Taylor+Otwell%2F1?name=caf%C3%A9', 'purpose' => 'café', 'expires_at' => null, 'key' => $appKey],
    ['sgid' => 'gid://laravel/person/2', 'purpose' => 'default', 'expires_at' => null, 'key' => $previousKey],
];

echo json_encode([
    'app_key' => $appKey,
    'previous_key' => $previousKey,
    'cases' => array_map(fn ($case) => [
        'sgid' => $case['sgid'],
        'purpose' => $case['purpose'],
        'expires_at' => $case['expires_at'],
        'signed_with_previous_key' => $case['key'] === $previousKey,
        'token' => verifier($case['key'])->generate([
            'sgid' => $case['sgid'],
            'purpose' => $case['purpose'],
            'expires_at' => $case['expires_at'],
        ]),
    ], $cases),
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE), PHP_EOL;
