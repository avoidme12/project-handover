"use client";

import Link from "next/link";
import { pricingPlans } from "@/lib/mock-data";

export default function PricingPage() {
  return (
    <>
      <div className="eyebrow">Тарифы</div>
      <h1 className="section-title">Стоимость для команд любого размера</h1>
      <p className="muted">
        Начните бесплатно, а когда команда вырастет — переходите на удобный тариф.
      </p>
      <div className="pricing-grid">
        {pricingPlans.map((plan) => (
          <article
            key={plan.id}
            className={`pricing-card ${plan.highlighted ? "highlighted" : ""}`}
          >
            <h2>{plan.name}</h2>
            <div className="muted">{plan.seats}</div>
            <div className="price">
              {plan.monthlyPrice === 0 ? "0 ₽" : `${plan.monthlyPrice} ₽`}
              <span className="muted small"> / мес</span>
            </div>
            <ul>
              {plan.features.map((feature) => (
                <li key={feature}>{feature}</li>
              ))}
            </ul>
            <Link
              className={`btn ${plan.highlighted ? "btn-primary" : "btn-secondary"} btn-md`}
              href="/register"
            >
              Выбрать тариф
            </Link>
          </article>
        ))}
      </div>
    </>
  );
}
