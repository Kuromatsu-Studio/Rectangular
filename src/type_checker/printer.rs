use crate::type_checker::{TypeChecker, types::StructId};

pub fn print_types_table(tc: &TypeChecker) {
    println!("-------TYPES------");
    println!("{:<8} {:<28} {:<10}", "TypeId", "Name", "MappedId");
    println!("{}", "-".repeat(50));

    for (idx, ty) in tc.types_slice().iter().enumerate() {
        let name = tc.type_name_at(idx);
        let mapped = tc
            .mapped_type_id(ty)
            .map(|id| format!("{}", id.0))
            .unwrap_or_else(|| "-".to_string());
        println!("{:<8} {:<28} {:<10}", idx, name, mapped);
    }

    println!();
    println!("-------EXPR TYPES------");
    println!("{:<10} {:<10} {:<28}", "ExprId", "TypeId", "Type");
    println!("{}", "-".repeat(52));

    for (expr_idx, maybe_ty_id) in tc.expr_types_slice().iter().enumerate() {
        match maybe_ty_id {
            Some(ty_id) => {
                println!(
                    "{:<10} {:<10} {:<28}",
                    expr_idx,
                    ty_id.0,
                    tc.type_name(*ty_id)
                );
            }
            None => {
                println!("{:<10} {:<10} {:<28}", expr_idx, "-", "<none>");
            }
        }
    }

    println!();
    println!("-------STRUCTS------");
    println!(
        "{:<10} {:<20} {:<12} {:<30}",
        "StructId", "Name", "Fields", "MappedTypeNode"
    );
    println!("{}", "-".repeat(76));

    for (idx, info) in tc.struct_infos_slice().iter().enumerate() {
        let struct_id = StructId(idx);
        let name = info.name.as_deref().unwrap_or("<anon>");
        let mapped_node = tc
            .mapped_struct_node(struct_id)
            .map(|node_id| format!("{}", node_id.0))
            .unwrap_or_else(|| "-".to_string());
        println!(
            "{:<10} {:<20} {:<12} {:<30}",
            idx,
            name,
            info.members.len(),
            mapped_node
        );
    }
}
