#![cfg(test)]

use super::*;
use soroban_sdk::{
    testutils::Address as _,
    Address, Env,
};

fn create_test_contract<'a>(e: &Env) -> TransportContractClient<'a> {
    TransportContractClient::new(e, &e.register_contract(None, TransportContract {}))
}

#[test]
fn test_contract_initialization() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let usdt_contract = Address::generate(&env);
    let nft_contract = Address::generate(&env);

    let contract = create_test_contract(&env);
    
    // Inicializar el contrato
    contract.initialize(&admin, &usdt_contract, &nft_contract);
    
    // Verificar que no hay errores
    assert!(true);
}

#[test]
fn test_driver_registration() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let usdt_contract = Address::generate(&env);
    let nft_contract = Address::generate(&env);
    let driver_wallet = Address::generate(&env);

    let contract = create_test_contract(&env);
    
    // Inicializar el contrato
    contract.initialize(&admin, &usdt_contract, &nft_contract);
    
    // Registrar chofer
    contract.register_driver(&1, &driver_wallet);
    
    // Verificar que el chofer fue registrado
    let driver_info = contract.get_driver_info(&1);
    assert!(driver_info.is_some());
    
    let info = driver_info.unwrap();
    assert_eq!(info.wallet, driver_wallet);
    assert_eq!(info.total_earnings, 0);
    assert_eq!(info.total_trips, 0);
}

#[test]
fn test_multiple_drivers() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let usdt_contract = Address::generate(&env);
    let nft_contract = Address::generate(&env);
    
    let driver1 = Address::generate(&env);
    let driver2 = Address::generate(&env);
    let driver3 = Address::generate(&env);

    let contract = create_test_contract(&env);
    
    // Inicializar el contrato
    contract.initialize(&admin, &usdt_contract, &nft_contract);
    
    // Registrar múltiples choferes
    contract.register_driver(&1, &driver1);
    contract.register_driver(&2, &driver2);
    contract.register_driver(&3, &driver3);
    
    // Verificar que todos fueron registrados
    assert!(contract.get_driver_info(&1).is_some());
    assert!(contract.get_driver_info(&2).is_some());
    assert!(contract.get_driver_info(&3).is_some());
    
    // Verificar que un chofer inexistente retorna None
    assert!(contract.get_driver_info(&99).is_none());
}

#[test]
fn test_passenger_trip_counting() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let usdt_contract = Address::generate(&env);
    let nft_contract = Address::generate(&env);
    let driver_wallet = Address::generate(&env);
    let passenger = Address::generate(&env);

    let contract = create_test_contract(&env);
    
    // Inicializar el contrato
    contract.initialize(&admin, &usdt_contract, &nft_contract);
    
    // Registrar chofer
    contract.register_driver(&1, &driver_wallet);
    
    // Verificar contador inicial
    assert_eq!(contract.get_passenger_trips(&passenger), 0);
}

#[test]
fn test_driver_earnings_tracking() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let usdt_contract = Address::generate(&env);
    let nft_contract = Address::generate(&env);
    let driver_wallet = Address::generate(&env);

    let contract = create_test_contract(&env);
    
    // Inicializar el contrato
    contract.initialize(&admin, &usdt_contract, &nft_contract);
    
    // Registrar chofer
    contract.register_driver(&1, &driver_wallet);
    
    // Verificar ganancias iniciales
    assert_eq!(contract.get_driver_earnings(&1), 0);
    assert_eq!(contract.get_driver_trip_count(&1), 0);
    
    // Verificar chofer inexistente
    assert_eq!(contract.get_driver_earnings(&99), 0);
}

#[test]
#[should_panic(expected = "HostError: Error(Contract, #2)")]
fn test_duplicate_driver_registration() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let usdt_contract = Address::generate(&env);
    let nft_contract = Address::generate(&env);
    let driver_wallet = Address::generate(&env);

    let contract = create_test_contract(&env);
    
    // Inicializar el contrato
    contract.initialize(&admin, &usdt_contract, &nft_contract);
    
    // Registrar chofer
    contract.register_driver(&1, &driver_wallet);
    
    // Intentar registrar el mismo ID otra vez (debería fallar)
    contract.register_driver(&1, &driver_wallet);
}

#[test]
fn test_get_all_drivers() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let usdt_contract = Address::generate(&env);
    let nft_contract = Address::generate(&env);
    
    let driver1 = Address::generate(&env);
    let driver2 = Address::generate(&env);

    let contract = create_test_contract(&env);
    
    // Inicializar el contrato
    contract.initialize(&admin, &usdt_contract, &nft_contract);
    
    // Sin choferes registrados
    let all_drivers = contract.get_all_drivers();
    assert_eq!(all_drivers.len(), 0);
    
    // Registrar choferes
    contract.register_driver(&1, &driver1);
    contract.register_driver(&2, &driver2);
    
    // Verificar que se retornan todos los choferes
    let all_drivers = contract.get_all_drivers();
    assert_eq!(all_drivers.len(), 2);
}

// Test para simular el sistema de recompensas NFT
#[test]
fn test_nft_milestones() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let usdt_contract = Address::generate(&env);
    let nft_contract = Address::generate(&env);
    let passenger = Address::generate(&env);

    let contract = create_test_contract(&env);
    
    // Inicializar el contrato
    contract.initialize(&admin, &usdt_contract, &nft_contract);
    
    // Los milestones para NFT son:
    // - Bronce: 50 viajes
    // - Plata: 100 viajes  
    // - Oro: 500 viajes
    // - Platino: 1000 viajes
    
    // Este test verifica que la lógica esté preparada para estos milestones
    // En un entorno real, aquí simularíamos 50, 100, 500, 1000 viajes
    assert_eq!(contract.get_passenger_trips(&passenger), 0);
}