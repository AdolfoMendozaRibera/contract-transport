#![cfg(test)]

use super::*;
use soroban_sdk::{
    testutils::{Address as _, AuthorizedFunction, AuthorizedInvocation},
    token::{self, StellarAssetClient},
    Address, Env, String
};

// Struct para organizar los datos de prueba
struct TestData {
    env: Env,
    contract_address: Address,
    client: TransportContractClient<'static>,
    admin: Address,
    token_address: Address,
    token_client: token::Client<'static>,
    nft_contract: Address,
    chofer_wallet: Address,
    pasajero_wallet: Address,
}

impl TestData {
    fn new() -> Self {
        let env = Env::default();
        
        // Generar direcciones de prueba
        let admin = Address::generate(&env);
        let chofer_wallet = Address::generate(&env);
        let pasajero_wallet = Address::generate(&env);
        let nft_contract = Address::generate(&env);
        
        // Registrar y configurar el contrato de transporte
        let contract_address = env.register(TransportContract, ());
        let client = TransportContractClient::new(&env, &contract_address);
        
        // Crear token de prueba (simula USDC o cualquier token Stellar)
        let token_address = env.register(
            token::StellarAssetContract,
            token::StellarAssetInitArgs {
                asset_code: String::from_str(&env, "TEST"),
                asset_issuer: admin.clone(),
            }
        );
        let token_client = token::Client::new(&env, &token_address);
        
        Self {
            env,
            contract_address,
            client,
            admin,
            token_address,
            token_client,
            nft_contract,
            chofer_wallet,
            pasajero_wallet,
        }
    }
    
    fn setup_token_balances(&self) {
        // Crear tokens iniciales para el admin
        let token_admin = StellarAssetClient::new(&self.env, &self.token_address);
        token_admin.mint(&self.admin, &1_000_000); // 1M tokens
        
        // Transferir tokens al pasajero para que pueda pagar viajes
        self.token_client.transfer(
            &self.admin, 
            &self.pasajero_wallet, 
            &10_000 // 10k tokens para viajes
        );
    }
}

#[test]
fn test_inicializacion_contrato() {
    println!("🧪 Prueba: Inicialización del contrato");
    
    let test_data = TestData::new();
    
    // Inicializar el contrato con parámetros de prueba
    test_data.client.initialize(
        &test_data.admin,           // admin del contrato
        &test_data.token_address,   // token para pagos
        &test_data.nft_contract,    // contrato NFT (simulado)
        &10                         // recompensa cada 10 viajes
    );
    
    // Verificar que la configuración se guardó correctamente
    let config = test_data.client.get_reward_config();
    assert_eq!(config.viajes_required, 10);
    assert_eq!(config.active, true);
    
    // Verificar que el admin se configuró correctamente
    let admin_guardado = test_data.client.get_admin();
    assert_eq!(admin_guardado, test_data.admin);
    
    println!("✅ Contrato inicializado correctamente");
    println!("   - Admin: configurado");
    println!("   - Token de pago: configurado"); 
    println!("   - Recompensa cada: {} viajes", config.viajes_required);
}

#[test]
fn test_registro_chofer() {
    println!("🧪 Prueba: Registro de chofer");
    
    let test_data = TestData::new();
    
    // Inicializar contrato
    test_data.client.initialize(
        &test_data.admin,
        &test_data.token_address,
        &test_data.nft_contract,
        &10
    );
    
    let chofer_id = String::from_str(&test_data.env, "CHOFER_001");
    
    // Registrar chofer - debe autenticar con su wallet
    test_data.client
        .mock_auths(&[MockAuth {
            address: &test_data.chofer_wallet,
            invoke: &MockAuthInvoke {
                contract: &test_data.contract_address,
                fn_name: "registrar_chofer",
                args: (chofer_id.clone(), test_data.chofer_wallet.clone()).into_val(&test_data.env),
                sub_invokes: &[],
            },
        }])
        .registrar_chofer(&chofer_id, &test_data.chofer_wallet);
    
    // Verificar que el chofer se registró correctamente
    let wallet_guardada = test_data.client.get_chofer_wallet(&chofer_id);
    assert_eq!(wallet_guardada, Some(test_data.chofer_wallet.clone()));
    
    println!("✅ Chofer registrado exitosamente");
    println!("   - ID: {}", chofer_id.to_string());
    println!("   - Wallet: configurada correctamente");
}

#[test]
fn test_pago_viaje_simple() {
    println!("🧪 Prueba: Pago de viaje simple");
    
    let test_data = TestData::new();
    test_data.setup_token_balances();
    
    // Inicializar contrato
    test_data.client.initialize(
        &test_data.admin,
        &test_data.token_address,
        &test_data.nft_contract,
        &10
    );
    
    // Registrar chofer
    let chofer_id = String::from_str(&test_data.env, "CHOFER_001");
    test_data.client
        .mock_auths(&[MockAuth {
            address: &test_data.chofer_wallet,
            invoke: &MockAuthInvoke {
                contract: &test_data.contract_address,
                fn_name: "registrar_chofer",
                args: (chofer_id.clone(), test_data.chofer_wallet.clone()).into_val(&test_data.env),
                sub_invokes: &[],
            },
        }])
        .registrar_chofer(&chofer_id, &test_data.chofer_wallet);
    
    let monto_viaje = 100i128; // 100 tokens por viaje
    
    // Verificar balances iniciales
    let balance_chofer_inicial = test_data.token_client.balance(&test_data.chofer_wallet);
    let balance_pasajero_inicial = test_data.token_client.balance(&test_data.pasajero_wallet);
    let viajes_iniciales = test_data.client.get_viajes_pasajero(&test_data.pasajero_wallet);
    
    println!("📊 Estado inicial:");
    println!("   - Balance chofer: {}", balance_chofer_inicial);
    println!("   - Balance pasajero: {}", balance_pasajero_inicial);
    println!("   - Viajes pasajero: {}", viajes_iniciales);
    
    // Pagar viaje - el pasajero debe autorizar el pago
    test_data.client
        .mock_auths(&[MockAuth {
            address: &test_data.pasajero_wallet,
            invoke: &MockAuthInvoke {
                contract: &test_data.contract_address,
                fn_name: "pagar_viaje",
                args: (
                    test_data.pasajero_wallet.clone(),
                    chofer_id.clone(),
                    monto_viaje
                ).into_val(&test_data.env),
                sub_invokes: &[],
            },
        }])
        .pagar_viaje(&test_data.pasajero_wallet, &chofer_id, &monto_viaje);
    
    // Verificar resultados después del pago
    let balance_chofer_final = test_data.token_client.balance(&test_data.chofer_wallet);
    let balance_pasajero_final = test_data.token_client.balance(&test_data.pasajero_wallet);
    let viajes_finales = test_data.client.get_viajes_pasajero(&test_data.pasajero_wallet);
    
    println!("📊 Estado después del pago:");
    println!("   - Balance chofer: {}", balance_chofer_final);
    println!("   - Balance pasajero: {}", balance_pasajero_final);
    println!("   - Viajes pasajero: {}", viajes_finales);
    
    // Verificar que el pago se procesó correctamente
    assert_eq!(balance_chofer_final, balance_chofer_inicial + monto_viaje);
    assert_eq!(balance_pasajero_final, balance_pasajero_inicial - monto_viaje);
    assert_eq!(viajes_finales, viajes_iniciales + 1);
    
    println!("✅ Pago procesado exitosamente");
}

#[test]
fn test_multiples_viajes_contador() {
    println!("🧪 Prueba: Múltiples viajes y contador");
    
    let test_data = TestData::new();
    test_data.setup_token_balances();
    
    // Inicializar contrato
    test_data.client.initialize(
        &test_data.admin,
        &test_data.token_address,
        &test_data.nft_contract,
        &5 // Recompensa cada 5 viajes para probar más rápido
    );
    
    // Registrar 2 choferes diferentes
    let chofer_id_1 = String::from_str(&test_data.env, "CHOFER_001");
    let chofer_id_2 = String::from_str(&test_data.env, "CHOFER_002");
    let chofer_wallet_2 = Address::generate(&test_data.env);
    
    // Registrar chofer 1
    test_data.client
        .mock_auths(&[MockAuth {
            address: &test_data.chofer_wallet,
            invoke: &MockAuthInvoke {
                contract: &test_data.contract_address,
                fn_name: "registrar_chofer",
                args: (chofer_id_1.clone(), test_data.chofer_wallet.clone()).into_val(&test_data.env),
                sub_invokes: &[],
            },
        }])
        .registrar_chofer(&chofer_id_1, &test_data.chofer_wallet);
    
    // Registrar chofer 2
    test_data.client
        .mock_auths(&[MockAuth {
            address: &chofer_wallet_2,
            invoke: &MockAuthInvoke {
                contract: &test_data.contract_address,
                fn_name: "registrar_chofer",
                args: (chofer_id_2.clone(), chofer_wallet_2.clone()).into_val(&test_data.env),
                sub_invokes: &[],
            },
        }])
        .registrar_chofer(&chofer_id_2, &chofer_wallet_2);
    
    let monto_viaje = 50i128;
    
    println!("🚗 Simulando 4 viajes con diferentes choferes...");
    
    // Realizar 4 viajes alternando choferes
    for i in 0..4 {
        let chofer_id = if i % 2 == 0 { &chofer_id_1 } else { &chofer_id_2 };
        
        test_data.client
            .mock_auths(&[MockAuth {
                address: &test_data.pasajero_wallet,
                invoke: &MockAuthInvoke {
                    contract: &test_data.contract_address,
                    fn_name: "pagar_viaje",
                    args: (
                        test_data.pasajero_wallet.clone(),
                        chofer_id.clone(),
                        monto_viaje
                    ).into_val(&test_data.env),
                    sub_invokes: &[],
                },
            }])
            .pagar_viaje(&test_data.pasajero_wallet, chofer_id, &monto_viaje);
        
        let viajes_actuales = test_data.client.get_viajes_pasajero(&test_data.pasajero_wallet);
        println!("   Viaje {}: Total viajes = {}", i + 1, viajes_actuales);
    }
    
    // Verificar contador final
    let total_viajes = test_data.client.get_viajes_pasajero(&test_data.pasajero_wallet);
    assert_eq!(total_viajes, 4);
    
    println!("✅ Contador de viajes funciona correctamente");
    println!("   - Total viajes registrados: {}", total_viajes);
    println!("   - Con diferentes choferes: ✓");
}

#[test]
fn test_actualizacion_config_recompensas() {
    println!("🧪 Prueba: Actualización de configuración");
    
    let test_data = TestData::new();
    
    // Inicializar contrato
    test_data.client.initialize(
        &test_data.admin,
        &test_data.token_address,
        &test_data.nft_contract,
        &10
    );
    
    // Verificar configuración inicial
    let config_inicial = test_data.client.get_reward_config();
    assert_eq!(config_inicial.viajes_required, 10);
    assert_eq!(config_inicial.active, true);
    
    println!("⚙️  Configuración inicial: {} viajes, activo: {}", 
             config_inicial.viajes_required, config_inicial.active);
    
    // Actualizar configuración (solo el admin puede hacerlo)
    test_data.client
        .mock_auths(&[MockAuth {
            address: &test_data.admin,
            invoke: &MockAuthInvoke {
                contract: &test_data.contract_address,
                fn_name: "update_reward_config",
                args: (20u32, false).into_val(&test_data.env),
                sub_invokes: &[],
            },
        }])
        .update_reward_config(&20, &false);
    
    // Verificar que la configuración se actualizó
    let config_actualizado = test_data.client.get_reward_config();
    assert_eq!(config_actualizado.viajes_required, 20);
    assert_eq!(config_actualizado.active, false);
    
    println!("⚙️  Configuración actualizada: {} viajes, activo: {}", 
             config_actualizado.viajes_required, config_actualizado.active);
    
    println!("✅ Configuración actualizada correctamente");
}

use soroban_sdk::testutils::{MockAuth, MockAuthInvoke};

#[test]
fn test_flujo_completo() {
    println!("🧪 Prueba: Flujo completo del sistema");
    
    let test_data = TestData::new();
    test_data.setup_token_balances();
    
    println!("🔄 Ejecutando flujo completo...");
    
    // 1. Inicializar contrato
    test_data.client.initialize(
        &test_data.admin,
        &test_data.token_address,
        &test_data.nft_contract,
        &3 // Recompensa cada 3 viajes
    );
    println!("   ✓ Contrato inicializado");
    
    // 2. Registrar chofer
    let chofer_id = String::from_str(&test_data.env, "CHOFER_VIP");
    test_data.client
        .mock_auths(&[MockAuth {
            address: &test_data.chofer_wallet,
            invoke: &MockAuthInvoke {
                contract: &test_data.contract_address,
                fn_name: "registrar_chofer",
                args: (chofer_id.clone(), test_data.chofer_wallet.clone()).into_val(&test_data.env),
                sub_invokes: &[],
            },
        }])
        .registrar_chofer(&chofer_id, &test_data.chofer_wallet);
    println!("   ✓ Chofer registrado");
    
    // 3. Realizar 3 viajes para activar recompensa
    for i in 1..=3 {
        test_data.client
            .mock_auths(&[MockAuth {
                address: &test_data.pasajero_wallet,
                invoke: &MockAuthInvoke {
                    contract: &test_data.contract_address,
                    fn_name: "pagar_viaje",
                    args: (
                        test_data.pasajero_wallet.clone(),
                        chofer_id.clone(),
                        75i128
                    ).into_val(&test_data.env),
                    sub_invokes: &[],
                },
            }])
            .pagar_viaje(&test_data.pasajero_wallet, &chofer_id, &75);
        
        let viajes = test_data.client.get_viajes_pasajero(&test_data.pasajero_wallet);
        println!("   ✓ Viaje {} completado - Total: {} viajes", i, viajes);
    }
    
    // 4. Verificar estado final
    let viajes_totales = test_data.client.get_viajes_pasajero(&test_data.pasajero_wallet);
    let balance_final_chofer = test_data.token_client.balance(&test_data.chofer_wallet);
    
    assert_eq!(viajes_totales, 3);
    assert_eq!(balance_final_chofer, 225); // 3 viajes × 75 tokens
    
    println!("📊 Resumen final:");
    println!("   - Viajes totales del pasajero: {}", viajes_totales);
    println!("   - Tokens ganados por el chofer: {}", balance_final_chofer);
    println!("   - Sistema funcionando correctamente: ✅");
    
    println!("✅ Flujo completo ejecutado exitosamente");
}